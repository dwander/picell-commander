//! 작업대 칸 너비 — 두 판 사이와 오른쪽 패널 왼쪽 가장자리를 끌어 맞춘다. 손잡이와 끄는 동안의 리스너는 [`crate::ui::sash`],
//! 계산은 [`crate::ui::resize`].
//!
//! - **패널** — 패널마다 폭(px)을 든다. 판 둘이 [`PANE_MIN_W`] 씩은 남는 만큼만 넓어진다 — 끌 때는 그 한도에서 멈추고, 창이 좁거나
//!   패널을 더 열어 자리가 모자라면 패널이 [`PANEL_MIN_W`] 까지 줄어든다(flex). 든 폭은 그대로라 창이 넓어지면 돌아온다.
//! - **두 판** — 창의 나머지를 나눠 갖고, 왼쪽 판의 몫(0‥1)만 든다 — 창 폭이 바뀌어도 나눔이 그대로다. 두 판이 같은 폭인 자리에서
//!   잠깐 멈춘다([`resize::split`] — 그 자리에 붙어 있는 동안 손잡이 선이 강조색).
//!
//! 너비·열린 패널은 창마다 이 뷰가 든다. 끌기를 마치거나 패널을 여닫으면 기억한다([`crate::ui::layout_memory`]).

use super::Workbench;
use super::side_panel::SidePanel;
use crate::ui::layout_memory::{self, Layout};
use crate::ui::resize::{self, EVEN_SPLIT, Resize};
use crate::ui::sash::{SASH_W, SashLook, drag_listeners, sash};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Bounds, Context, Div, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    ParentElement as _, Pixels, SharedString, Stateful, Styled as _, canvas, px, relative,
};
use gpui_component::h_flex;
use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;

/// 판 하나가 지키는 폭.
const PANE_MIN_W: f32 = 160.0;
/// 두 판이 같은 폭인 자리에서 멈추는 거리 — 커서가 가운데에서 이만큼 더 가야 떨어진다.
const SPLIT_DETENT: f32 = 12.0;
/// 패널 폭 범위.
const PANEL_MIN_W: f32 = 180.0;
const PANEL_MAX_W: f32 = 640.0;

/// 끄는 경계.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    /// 두 판 사이.
    Split,
    /// 패널 왼쪽 가장자리.
    Panel(SidePanel),
}

/// 작업대 칸 너비 — 창마다.
pub struct Widths {
    /// 왼쪽 판의 몫(0‥1).
    split: f32,
    /// 패널 폭(든 값) — [`SidePanel`] 차례.
    panels: [f32; SidePanel::ALL.len()],
    /// 패널이 지금 실제로 그려진 폭 — 자리가 모자라 줄었으면 든 값보다 작다. 그릴 때(prepaint) 재어 두고 끌기를 시작·계산할 때
    /// 읽는다(render 는 읽지 않는다 — 이벤트 처리 쪽에서만 쓰는 값이라 `Rc<Cell>`).
    shown: [Rc<Cell<f32>>; SidePanel::ALL.len()],
    /// 끄는 중인 경계와 누를 때의 값(나눔은 몫, 패널은 보이던 폭).
    resizing: Option<(Edge, Resize)>,
}

impl Widths {
    /// 기억한 너비로 — 파일에서 온 값이라 범위 밖이면 맞춘다.
    pub fn remembered(layout: Layout) -> Self {
        let split = if layout.split.is_finite() && layout.split > 0.0 && layout.split < 1.0 { layout.split } else { EVEN_SPLIT };
        let panels = [layout.shelf, layout.preview].map(|width| resize::fit(width, PANEL_MIN_W, PANEL_MAX_W));
        Self { split, panels, shown: panels.map(|width| Rc::new(Cell::new(width))), resizing: None }
    }

    fn panel(&self, panel: SidePanel) -> f32 {
        self.panels[panel as usize]
    }

    fn shown(&self, panel: SidePanel) -> f32 {
        self.shown[panel as usize].get()
    }

    fn look(&self, edge: Edge) -> SashLook {
        match self.resizing {
            Some((Edge::Split, _)) if edge == Edge::Split && self.split == EVEN_SPLIT => SashLook::Snapped,
            Some((resizing, _)) if resizing == edge => SashLook::Dragging,
            _ => SashLook::Idle,
        }
    }
}

/// 기억한 열린 패널.
pub fn remembered_panels(layout: Layout) -> BTreeSet<SidePanel> {
    SidePanel::ALL
        .into_iter()
        .filter(|panel| match panel {
            SidePanel::Shelf => layout.shelf_open,
            SidePanel::Preview => layout.preview_open,
        })
        .collect()
}

/// 열린 패널을 기억한다 — 패널을 여닫을 때.
pub fn remember_panels(panels: &BTreeSet<SidePanel>, cx: &mut App) {
    let (shelf, preview) = (panels.contains(&SidePanel::Shelf), panels.contains(&SidePanel::Preview));
    layout_memory::remember(cx, |layout| {
        layout.shelf_open = shelf;
        layout.preview_open = preview;
    });
}

impl Workbench {
    /// 두 판 자리 — 왼쪽 판 | 경계선 | 오른쪽 판, 경계선 위에 손잡이. 패널이 쓰고 남은 폭을 나눔대로 나눠 갖는다(경계선 몫은 둘이
    /// 반씩 내준다 — 가운데면 두 판이 같은 폭이다). 두 판이 최소 폭 아래로 줄지 않아, 자리가 모자라면 패널이 먼저 줄어든다.
    pub(super) fn panes_area(&self, left: AnyElement, right: AnyElement, divider: AnyElement, cx: &Context<Self>) -> Div {
        let split = self.widths.split;
        let slot = |pane: AnyElement, share: f32| h_flex().h_full().min_w_0().flex_basis(relative(share)).child(pane);
        h_flex()
            .relative()
            .flex_1()
            .min_w(px(PANE_MIN_W * 2.0))
            .h_full()
            .child(slot(left, split))
            .child(divider)
            .child(slot(right, 1.0 - split))
            .child(self.edge_sash(Edge::Split, cx).left(relative(split)).ml(px(-SASH_W / 2.0)))
            .when(self.is_resizing(Edge::Split), |area| area.child(self.resize_listeners(cx)))
    }

    /// 패널 자리 — 경계선 | 패널 몸통, 경계선 위에 손잡이. 든 폭으로 서되 자리가 모자라면 [`PANEL_MIN_W`] 까지 줄어든다. 실제 폭은
    /// 그릴 때 재어 둔다([`Widths::shown`]).
    pub(super) fn panel_slot(&self, panel: SidePanel, divider: AnyElement, body: AnyElement, cx: &Context<Self>) -> Div {
        let shown = self.widths.shown[panel as usize].clone();
        let measure = canvas(move |bounds, _, _| shown.set(bounds.size.width.as_f32()), |_, _, _, _| {}).absolute().size_full();
        h_flex()
            .relative()
            .h_full()
            .flex_basis(px(self.widths.panel(panel)))
            .flex_shrink_1()
            .min_w(px(PANEL_MIN_W))
            .child(divider)
            .child(body)
            .child(measure)
            .child(self.edge_sash(Edge::Panel(panel), cx).left(px(-SASH_W / 2.0)))
    }

    /// 판 줄 — 패널을 끄는 동안 줄 전체 폭이 있어야 패널이 넓어질 한도를 잰다.
    pub(super) fn with_panel_listeners(&self, row: Div, cx: &Context<Self>) -> Div {
        let panel_resizing = matches!(self.widths.resizing, Some((Edge::Panel(_), _)));
        row.relative().when(panel_resizing, |row| row.child(self.resize_listeners(cx)))
    }

    fn is_resizing(&self, edge: Edge) -> bool {
        self.widths.resizing.is_some_and(|(resizing, _)| resizing == edge)
    }

    fn edge_sash(&self, edge: Edge, cx: &Context<Self>) -> Stateful<Div> {
        let id: SharedString = match edge {
            Edge::Split => "pane-split-sash".into(),
            Edge::Panel(panel) => format!("panel-sash-{}", panel as usize).into(),
        };
        sash(id, self.widths.look(edge), cx).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                this.begin_resize(edge, event.position.x, cx);
                // 판의 빈 자리 누름(고름 걷기)까지 가지 않게.
                cx.stop_propagation();
            }),
        )
    }

    /// 끄는 동안의 창 단위 리스너 — 놓인 자리(판 두 자리·판 줄)의 사각형을 함께 받는다.
    fn resize_listeners(&self, cx: &Context<Self>) -> impl IntoElement {
        let (this, end) = (cx.entity().downgrade(), cx.entity().downgrade());
        drag_listeners(
            move |x, bounds, _, cx| {
                let _ = this.update(cx, |workbench, cx| workbench.resize_to(x, bounds, cx));
            },
            move |_, cx| {
                let _ = end.update(cx, |workbench, cx| workbench.end_resize(cx));
            },
        )
    }

    /// 경계를 눌렀다 — 누를 때의 값을 든다. 패널은 **보이던** 폭에서 시작한다 — 자리가 모자라 줄어 있던 패널을 든 폭에서
    /// 시작하면 첫 움직임에 가장자리가 튄다.
    fn begin_resize(&mut self, edge: Edge, x: Pixels, cx: &mut Context<Self>) {
        let start = match edge {
            Edge::Split => self.widths.split,
            Edge::Panel(panel) => self.widths.shown(panel),
        };
        self.widths.resizing = Some((edge, Resize::new(x.as_f32(), start)));
        cx.notify();
    }

    fn resize_to(&mut self, x: Pixels, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        let Some((edge, resizing)) = self.widths.resizing else {
            return;
        };
        let x = x.as_f32();
        let total = bounds.size.width.as_f32();
        let changed = match edge {
            Edge::Split => {
                // 리스너는 두 판 자리 안에 있다 — 그 폭이 두 판을 합친 폭이다. 누를 때의 몫을 지금 폭의 px 로 바꿔 커서가
                // 움직인 만큼 더한다.
                let left = resizing.start() * total + resizing.moved(x);
                let split = resize::split(left, total, PANE_MIN_W, SPLIT_DETENT);
                std::mem::replace(&mut self.widths.split, split) != split
            }
            Edge::Panel(panel) => {
                // 리스너는 판 줄에 있다 — 줄 폭에서 다른 패널(보이는 폭)과 두 판의 최소 폭을 뺀 만큼까지.
                let others: f32 = self.panels.iter().filter(|&&open| open != panel).map(|&open| self.widths.shown(open)).sum();
                let max = PANEL_MAX_W.min(total - others - PANE_MIN_W * 2.0);
                let width = resize::fit(resizing.grow_left(x), PANEL_MIN_W, max);
                std::mem::replace(&mut self.widths.panels[panel as usize], width) != width
            }
        };
        if changed {
            cx.notify();
        }
    }

    /// 끌기를 마쳤다 — 그 경계의 너비를 기억한다.
    fn end_resize(&mut self, cx: &mut Context<Self>) {
        let Some((edge, _)) = self.widths.resizing.take() else {
            return;
        };
        let (split, shelf, preview) = (self.widths.split, self.widths.panel(SidePanel::Shelf), self.widths.panel(SidePanel::Preview));
        layout_memory::remember(cx, |layout| match edge {
            Edge::Split => layout.split = split,
            Edge::Panel(SidePanel::Shelf) => layout.shelf = shelf,
            Edge::Panel(SidePanel::Preview) => layout.preview = preview,
        });
        cx.notify();
    }
}
