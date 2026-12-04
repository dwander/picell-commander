//! 탭줄 — 타이틀바 가운데. 창마다 하나.
//!
//! 탭은 레이아웃 엔진이 아니라 [`StripGeometry`] 로 직접 배치한다(절대 위치). 끌기 판정이 다른 창의 탭
//! 자리를 그 창을 그리지 않고 계산해야 하기 때문이다([`super::drag`]). 자리가 바뀐 탭은 미끄러져 간다
//! ([`SlideSet`]).
//!
//! 탭은 [`occlude`](gpui::InteractiveElement::occlude) 로 타이틀바의 창 끌기 자리에서 빼낸다 — 안 빼면 Windows 가 그 자리를
//! 제목 표시줄(HTCAPTION)로 판정해 OS 가 마우스를 가져간다. 탭 사이·뒤의 빈 자리는 그대로 창 끌기 자리다.
//!
//! 탭이 많으면 크롬처럼 모두 고르게 줄어든다([`StripGeometry::tab_width`]). 좁아지면 이름을 감추고 아이콘만
//! (고른 탭은 닫기 단추만) 남기고, 바닥 폭에서도 넘치면 탭 자리 끝에서 자른다 — [+] 단추와 창 조절 단추는 늘 보인다.

use super::TabList;
use super::drag;
use super::layout::{self, NEW_TAB_SIZE, StripGeometry, TAB_COMPACT_W, TAB_H, TAB_TOP};
use super::shape::FLARE;
use super::tab_chip::{CLOSE_MIN_W, TabChip, TabTone};
use super::tween::SlideSet;
use crate::assets::AppIcon;
use crate::ui::frame_edge::FRAME_EDGE;
use crate::workspace::{WorkspaceId, WorkspaceStore};
use gpui::{
    AnyElement, App, Context, DispatchPhase, Entity, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, canvas, div, point, px,
};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum SlideKey {
    Tab(WorkspaceId),
    NewTab,
}

/// 이번 프레임에 그릴 탭 한 장.
struct Placed {
    id: WorkspaceId,
    slot: usize,
    /// 몸통 왼쪽 끝(줄 좌표) — 미끄러지는 중이면 그 중간값.
    x: f32,
    tone: TabTone,
    /// 커서를 따라가는 탭.
    dragged: bool,
}

pub struct TabStrip {
    list: Entity<TabList>,
    hovered: Option<WorkspaceId>,
    slides: SlideSet<SlideKey>,
    /// 탭줄 자리 — 창 배치가 바뀌어도 이 값이 같으면(높이만 바뀌거나 창이 옮겨지면) 다시 그리지 않는다.
    geometry: StripGeometry,
    _subscriptions: [Subscription; 3],
}

impl TabStrip {
    pub fn new(list: Entity<TabList>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let drag = drag::entity(cx);
        let subscriptions = [
            cx.observe(&list, |_, _, cx| cx.notify()),
            cx.observe(&drag, |_, _, cx| cx.notify()),
            // 탭줄 자리는 창 폭·전체화면에서 나온다. gpui-fast 는 부모가 다시 그려져도 자식 뷰를 다시 그리지 않으므로 직접 본다.
            cx.observe_window_bounds(window, |this, window, cx| {
                let geometry = super::strip_geometry(window);
                if geometry != this.geometry {
                    this.geometry = geometry;
                    cx.notify();
                }
            }),
        ];
        Self {
            list,
            hovered: None,
            slides: SlideSet::default(),
            geometry: super::strip_geometry(window),
            _subscriptions: subscriptions,
        }
    }

    /// [+] — 새 작업공간을 맨 뒤에 열고 고른다.
    fn new_tab(&mut self, cx: &mut Context<Self>) {
        let id = WorkspaceStore::create(cx);
        self.list.update(cx, |list, cx| {
            list.insert(usize::MAX, id);
            cx.notify();
        });
    }

    fn set_hovered(&mut self, id: WorkspaceId, hovered: bool, cx: &mut Context<Self>) {
        let next = match (hovered, self.hovered) {
            (true, _) => Some(id),
            (false, Some(current)) if current == id => None,
            (false, current) => current,
        };
        if next != self.hovered {
            self.hovered = next;
            cx.notify();
        }
    }

    /// 이번 프레임의 탭 배치 — 끌기 미리보기를 반영하고, 미끄러지는 중이면 다음 프레임을 청한다.
    fn place(&mut self, geometry: StripGeometry, window: &mut Window, cx: &App) -> (Vec<Placed>, f32, f32) {
        let me = window.window_handle().window_id();
        let drag_state = drag::entity(cx).read(cx);
        let preview = drag_state.preview(me);
        let hovered = if drag_state.is_dragging() { None } else { self.hovered };
        let list = self.list.read(cx);
        let tabs = list.tabs();
        let active = list.active();

        let lifted = preview.filter(|p| p.lifted).map(|p| p.tab);
        let others: Vec<WorkspaceId> = tabs.iter().copied().filter(|t| Some(*t) != lifted).collect();
        let insert = preview.and_then(|p| p.insert.map(|insert| (p.tab, insert)));
        let count = others.len() + usize::from(insert.is_some());
        let tab_width = geometry.tab_width(count);
        let shown_active = drag::shown_active(tabs, active, preview);
        let tone_of = |id: WorkspaceId| {
            if shown_active == Some(id) {
                TabTone::Active
            } else if hovered == Some(id) {
                TabTone::Hovered
            } else {
                TabTone::Plain
            }
        };

        let now = Instant::now();
        let mut moving = false;
        let slots = layout::slots_with_insert(others.len(), insert.map(|(_, i)| i.slot));
        let mut placed: Vec<Placed> = others
            .iter()
            .zip(slots)
            .map(|(&id, slot)| {
                let (x, animating) = self.slides.place(SlideKey::Tab(id), StripGeometry::slot_x(slot, tab_width), now);
                moving |= animating;
                Placed { id, slot, x, tone: tone_of(id), dragged: false }
            })
            .collect();
        if let Some((id, insert)) = insert {
            // 커서를 따라가는 탭은 미끄러지지 않는다. 놓으면 여기서 제자리로 미끄러져 들어간다.
            self.slides.snap(SlideKey::Tab(id), insert.left, now);
            placed.push(Placed { id, slot: insert.slot, x: insert.left, tone: TabTone::Active, dragged: true });
        }
        let (new_tab_x, animating) =
            self.slides.place(SlideKey::NewTab, geometry.new_tab_x(count, tab_width), now);
        moving |= animating;
        self.slides.retain(|key| match key {
            SlideKey::NewTab => true,
            SlideKey::Tab(id) => placed.iter().any(|p| p.id == *id),
        });
        if moving {
            window.request_animation_frame();
        }
        (placed, tab_width, new_tab_x)
    }

    fn render_tab(
        &self,
        placed: &Placed,
        separator: bool,
        tab_width: f32,
        geometry: StripGeometry,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = placed.id;
        let title = WorkspaceStore::title(id, cx);
        // 누른 자리에서 탭 몸통 왼쪽 위까지의 거리를 재려고 몸통 위치(창 좌표)를 쥐어 둔다.
        let body_origin = point(px(geometry.left + placed.x), px(TAB_TOP));
        let closable = !placed.dragged
            && (placed.tone == TabTone::Active || (placed.tone == TabTone::Hovered && tab_width >= CLOSE_MIN_W));
        let mut chip = TabChip::new(("tab-close", id.as_u64()), title, placed.tone)
            .separator(separator)
            .frame_edge(FRAME_EDGE)
            .compact(tab_width < TAB_COMPACT_W);
        if closable {
            let list = self.list.clone();
            chip = chip.on_close(move |_, window, cx| close_tab(&list, id, window, cx));
        }

        div()
            .id(("tab", id.as_u64()))
            .absolute()
            .left(px(placed.x))
            .top(px(TAB_TOP))
            .w(px(tab_width))
            // 높이(`TAB_H`) 대신 아래 끝을 타이틀바 아래 끝에 붙인다 — GPUI 는 적은 길이를 물리 px 로 먼저 반올림해
            // (반은 버림) 150% 에서 7 + 33 이 10 + 49 = 59 dp 로, 타이틀바(60 dp) 맨 아래 구분선 한 줄이 고른 탭 밑에
            // 남았다. 모서리는 배치 뒤 절대 좌표로 반올림돼 타이틀바 아래 끝과 같은 줄에 닫힌다.
            .bottom_0()
            .occlude()
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| this.set_hovered(id, *hovered, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    // 타이틀바의 창 끌기로 번지지 않게.
                    cx.stop_propagation();
                    this.list.update(cx, |list, cx| {
                        if list.activate(id) {
                            cx.notify();
                        }
                    });
                    drag::press(id, event.position, body_origin, tab_width, window, cx);
                }),
            )
            // 가운데 단추로 누르면 닫는다 — 브라우저 탭과 같다.
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(move |this, _: &MouseUpEvent, window, cx| {
                    cx.stop_propagation();
                    close_tab(&this.list, id, window, cx);
                }),
            )
            .child(chip)
            .into_any_element()
    }
}

/// 탭을 닫는다 — 작업공간도 지운다. 마지막 탭이면 창을 닫는다.
fn close_tab(list: &Entity<TabList>, id: WorkspaceId, window: &mut Window, cx: &mut App) {
    WorkspaceStore::remove(id, cx);
    super::remove_tab(list, id, window, cx);
}

/// 창 단위 마우스 리스너 — 커서가 창 밖에 있어도 누른 창에는 이벤트가 온다(마우스 캡처). 끌기 판정은
/// [`drag`] 가 한다. 요소 리스너는 자기 위에 커서가 있을 때만 불리므로 이 길이 따로 필요하다.
fn drag_listeners() -> impl IntoElement {
    canvas(
        |_, _, _| {},
        |_, _, window, _| {
            window.on_mouse_event(|event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture {
                    drag::handle_mouse_move(event, window, cx);
                }
            });
            window.on_mouse_event(|event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && drag::handle_mouse_up(event, window, cx) {
                    cx.stop_propagation();
                }
            });
        },
    )
    .absolute()
    .size_full()
}

impl Render for TabStrip {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let geometry = self.geometry;
        let (mut placed, tab_width, new_tab_x) = self.place(geometry, window, cx);

        // 구분선: 이웃한 두 탭이 모두 바탕 없이 글자만일 때 그 사이에만 긋는다.
        let plain_slots: Vec<usize> = placed
            .iter()
            .filter(|p| p.tone == TabTone::Plain && !p.dragged)
            .map(|p| p.slot)
            .collect();
        let separator = |p: &Placed| {
            p.slot > 0 && plain_slots.contains(&p.slot) && plain_slots.contains(&(p.slot - 1))
        };
        // 칠하는 차례: 글자만인 탭 → 고른 탭 → 끄는 탭 — 고른 탭의 헤일로가 이웃 위로 올라온다.
        placed.sort_by_key(|p| (p.dragged, p.tone == TabTone::Active));
        let tabs: Vec<AnyElement> = placed
            .iter()
            .map(|p| self.render_tab(p, separator(p), tab_width, geometry, cx))
            .collect();

        let theme = cx.theme();
        let new_tab = div()
            .id("new-tab")
            .absolute()
            .left(px(new_tab_x))
            .top(px(TAB_TOP + (TAB_H - NEW_TAB_SIZE) / 2.0))
            .size(px(NEW_TAB_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .text_color(theme.tab_foreground)
            .hover(|style| style.bg(theme.tab))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(|this, _, _, cx| this.new_tab(cx)))
            .child(Icon::new(AppIcon::Plus).small());

        // 탭 자리: 넘친 탭을 자르되 첫 탭·마지막 탭의 헤일로는 살리려고 양옆으로 퍼짐 폭만큼 넓힌다.
        // 잘린 자리는 그려지지도 눌리지도 않는다(히트 영역도 함께 잘린다).
        let tab_area = div()
            .absolute()
            .left(px(-FLARE))
            .top_0()
            .w(px(geometry.tabs_width() + 2.0 * FLARE))
            .h_full()
            .overflow_hidden()
            .child(div().absolute().left(px(FLARE)).top_0().size_full().children(tabs));

        div()
            .size_full()
            .relative()
            .child(drag_listeners())
            .child(tab_area)
            .child(new_tab)
    }
}
