//! 판 목록의 열 — 이름·수정한 날짜·유형·크기. 머리와 행이 같은 칸 배치([`Columns::cells`])를 써서 자리가 똑같이 계산된다.
//!
//! - **폭** — 이름 열은 남는 폭을 갖고(가변), 나머지 열은 폭(px)을 든다. 자리가 모자라면 이름 열이 [`NAME_MIN_W`] 까지 줄고,
//!   그다음 나머지 열이 든 폭에 비례해 [`COLUMN_MIN_W`] 까지 줄어든다(flex — 든 폭은 그대로라 판이 넓어지면 돌아온다).
//! - **조절** — 머리의 폭을 든 열마다 왼쪽에 구분선이 있고, 그 구분선을 끌면 **오른쪽 열**의 폭이 바뀐다(이름 열이 그만큼 내준다).
//!   열들이 판 오른쪽에 붙어 서므로 이렇게 해야 구분선이 커서를 따라온다. 손잡이·끄는 동안의 리스너는 [`crate::ui::sash`].
//! - **기억** — 판마다 따로 든다(창마다 — 왼쪽 판·오른쪽 판). 끌기를 마치면 그 판의 폭을 기억한다([`crate::ui::layout_memory`]).
//!
//! 목록 오른쪽에는 스크롤 막대 자리([`SCROLLBAR_LANE`])를 늘 비워 둔다 — 머리도 같은 자리를 비워 열이 행과 맞는다.

use super::Workbench;
use crate::ui::divider::Divider;
use crate::ui::layout_memory::{self, ColumnWidths};
use crate::ui::resize::{self, Resize};
use crate::ui::sash::{SASH_W, SashLook, drag_listeners, sash};
use crate::ui::thin_scrollbar::SCROLLBAR_LANE;
use crate::workspace::Side;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Bounds, Context, Div, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    ParentElement as _, Pixels, SharedString, Styled as _, canvas, div, px,
};
use gpui_component::{ActiveTheme as _, h_flex};
use std::cell::Cell;
use std::rc::Rc;

/// 열 머리 높이.
const COLUMN_HEADER_H: f32 = 26.0;
/// 행 양옆 여백과 열 사이 — 머리 구분선이 열 사이 가운데에 서므로 구분선과 양옆 글자 사이는 그 절반(8)이다.
const ROW_PAD_X: f32 = 12.0;
const COLUMN_GAP: f32 = 16.0;
/// 이름 열이 지키는 폭.
const NAME_MIN_W: f32 = 80.0;
/// 폭을 든 열이 줄어들 수 있는 끝.
const COLUMN_MIN_W: f32 = 48.0;

/// 폭을 든 열 — 이름 열 오른쪽에 이 차례로 선다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Modified,
    Kind,
    Size,
}

impl Column {
    const ALL: [Self; 3] = [Self::Modified, Self::Kind, Self::Size];

    fn title(self) -> &'static str {
        match self {
            Self::Modified => "수정한 날짜",
            Self::Kind => "유형",
            Self::Size => "크기",
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// 열 폭 — 창마다, 판마다 따로.
pub struct Columns {
    /// 판마다 든 폭 — [`Side`]·[`Column::ALL`] 차례.
    widths: [[f32; 3]; 2],
    /// 판마다 열이 지금 실제로 그려진 폭 — 자리가 모자라 줄었으면 든 값보다 작다. 머리를 그릴 때(prepaint) 재어 두고 끌기를
    /// 시작·계산할 때 읽는다(render 는 읽지 않는다 — 이벤트 처리 쪽에서만 쓰는 값이라 `Rc<Cell>`).
    shown: [[Rc<Cell<f32>>; 3]; 2],
    /// 끄는 중인 판·열과 누를 때의 (보이던) 폭.
    resizing: Option<(Side, Column, Resize)>,
}

impl Columns {
    /// 판마다 기억한 폭으로 — 파일에서 온 값이라 너무 좁으면 맞춘다.
    pub fn remembered(left: ColumnWidths, right: ColumnWidths) -> Self {
        let widths =
            [left, right].map(|widths| [widths.modified, widths.kind, widths.size].map(|width| width.max(COLUMN_MIN_W)));
        let shown = widths.map(|side| side.map(|width| Rc::new(Cell::new(width))));
        Self { widths, shown, resizing: None }
    }

    fn width(&self, side: Side, column: Column) -> f32 {
        self.widths[side.index()][column.index()]
    }

    fn shown(&self, side: Side, column: Column) -> f32 {
        self.shown[side.index()][column.index()].get()
    }

    /// 행 한 줄의 칸 배치 — 이름 칸, 그리고 폭을 든 열마다 칸. 행은 칸 안 글자를 말줄임으로 자른다.
    pub fn cells(&self, side: Side, name: impl IntoElement, values: [AnyElement; 3]) -> Div {
        let [modified, kind, size] = values;
        let cell = |column: Column, value: AnyElement| {
            self.slot(side, column).overflow_hidden().whitespace_nowrap().text_ellipsis().child(value)
        };
        row_layout()
            .child(name_slot().child(name))
            .child(cell(Column::Modified, modified))
            .child(cell(Column::Kind, kind))
            .child(cell(Column::Size, size).text_right())
    }

    /// 폭을 든 열의 자리 — 든 폭으로 서되 자리가 모자라면 줄어든다.
    fn slot(&self, side: Side, column: Column) -> Div {
        div().flex_basis(px(self.width(side, column))).flex_shrink_1().min_w(px(COLUMN_MIN_W))
    }

    fn look(&self, side: Side, column: Column) -> SashLook {
        if self.resizing.is_some_and(|(s, c, _)| s == side && c == column) { SashLook::Dragging } else { SashLook::Idle }
    }
}

/// 칸이 늘어선 한 줄 — 머리와 행이 같이 쓴다.
fn row_layout() -> Div {
    h_flex().px(px(ROW_PAD_X)).gap(px(COLUMN_GAP)).items_center()
}

/// 이름 칸 — 남는 폭을 갖는다.
fn name_slot() -> Div {
    h_flex().flex_1().min_w(px(NAME_MIN_W)).overflow_hidden()
}

impl Workbench {
    /// 판의 열 머리 — 열 이름, 폭을 든 열마다 왼쪽에 구분선과 끄는 손잡이. 오른쪽에 스크롤 막대 자리를 비운다.
    pub(super) fn column_header(&self, side: Side, cx: &Context<Self>) -> impl IntoElement {
        let columns = &self.columns;
        let header_cell = |column: Column| {
            let shown = columns.shown[side.index()][column.index()].clone();
            let measure =
                canvas(move |bounds, _, _| shown.set(bounds.size.width.as_f32()), |_, _, _, _| {}).absolute().size_full();
            // 머리 위아래 경계선(경로 머리 밑·행 위)에 닿게 머리 높이 전체로.
            let separator =
                div().absolute().left(px(-COLUMN_GAP / 2.0)).top_0().bottom_0().child(Divider::vertical().in_well());
            let id = SharedString::from(format!("column-sash-{}-{}", side.index(), column.index()));
            let handle = sash(id, columns.look(side, column), cx).left(px(-(COLUMN_GAP + SASH_W) / 2.0)).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.begin_column_resize(side, column, event.position.x, cx);
                    // 판의 빈 자리 누름(고름 걷기)까지 가지 않게.
                    cx.stop_propagation();
                }),
            );
            let title = div().w_full().overflow_hidden().whitespace_nowrap().text_ellipsis().child(column.title());
            columns
                .slot(side, column)
                .relative()
                .h_full()
                .flex()
                .items_center()
                .when(column == Column::Size, |cell| cell.justify_end().text_right())
                .child(title)
                .child(measure)
                .child(separator)
                .child(handle)
        };
        let resizing_here = columns.resizing.is_some_and(|(s, ..)| s == side);
        h_flex()
            .relative()
            .flex_shrink_0()
            .h(px(COLUMN_HEADER_H))
            .pr(px(SCROLLBAR_LANE))
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(
                row_layout()
                    .flex_1()
                    .h_full()
                    .child(name_slot().child("이름"))
                    .children(Column::ALL.map(header_cell)),
            )
            .when(resizing_here, |header| header.child(self.column_listeners(cx)))
    }

    /// 끄는 동안의 창 단위 리스너 — 그 판의 머리 사각형을 함께 받는다.
    fn column_listeners(&self, cx: &Context<Self>) -> impl IntoElement {
        let (this, end) = (cx.entity().downgrade(), cx.entity().downgrade());
        drag_listeners(
            move |x, bounds, _, cx| {
                let _ = this.update(cx, |workbench, cx| workbench.resize_column(x, bounds, cx));
            },
            move |_, cx| {
                let _ = end.update(cx, |workbench, cx| workbench.end_column_resize(cx));
            },
        )
    }

    /// 열 구분선을 눌렀다 — 그 열이 **보이던** 폭에서 시작한다(줄어 있던 열을 든 폭에서 시작하면 첫 움직임에 구분선이 튄다).
    fn begin_column_resize(&mut self, side: Side, column: Column, x: Pixels, cx: &mut Context<Self>) {
        let start = self.columns.shown(side, column);
        self.columns.resizing = Some((side, column, Resize::new(x.as_f32(), start)));
        cx.notify();
    }

    /// 왼쪽으로 끌면 그 열이 넓어진다 — 이름 열이 [`NAME_MIN_W`] 까지 내주는 만큼까지.
    fn resize_column(&mut self, x: Pixels, header: Bounds<Pixels>, cx: &mut Context<Self>) {
        let Some((side, column, resizing)) = self.columns.resizing else {
            return;
        };
        let others: f32 = Column::ALL.into_iter().filter(|&other| other != column).map(|other| self.columns.shown(side, other)).sum();
        let gaps = COLUMN_GAP * Column::ALL.len() as f32;
        let room = header.size.width.as_f32() - SCROLLBAR_LANE - ROW_PAD_X * 2.0 - gaps - NAME_MIN_W - others;
        let width = resize::fit(resizing.grow_left(x.as_f32()), COLUMN_MIN_W, room);
        if std::mem::replace(&mut self.columns.widths[side.index()][column.index()], width) != width {
            cx.notify();
        }
    }

    /// 끌기를 마쳤다 — 그 판의 열 폭을 기억한다.
    fn end_column_resize(&mut self, cx: &mut Context<Self>) {
        let Some((side, ..)) = self.columns.resizing.take() else {
            return;
        };
        let [modified, kind, size] = self.columns.widths[side.index()];
        let widths = ColumnWidths { modified, kind, size };
        layout_memory::remember(cx, |layout| match side {
            Side::Left => layout.left_columns = widths,
            Side::Right => layout.right_columns = widths,
        });
        cx.notify();
    }
}
