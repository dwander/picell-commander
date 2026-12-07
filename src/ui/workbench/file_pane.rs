//! 판 하나 — 경로 머리·열 머리·항목 행 (프로토타입: 항목은 목업).
//!
//! 판을 누르면 그 판이 초점을 받는다 — 빈 자리면 고름을 걷고, 행이면 그 항목을 고른다(Ctrl·⌘ 는 넣고 빼기).
//! 초점 판은 경로 머리 위 끝에 강조색 굵은 선(명령 모음 밑선 위에 겹친다)이 서고, 폴더 아이콘이 강조색·경로가 본문 글자색이 된다.

use super::Workbench;
use crate::assets::AppIcon;
use crate::ui::divider::Divider;
use crate::workspace::{Pane, Side};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, Div, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, ParentElement as _, Styled as _,
    div, px,
};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};

/// 판 머리(경로) 높이 — 오른쪽 패널 머리도 이 높이라 머리 밑 구분선이 한 줄로 이어진다.
pub const PANE_HEADER_H: f32 = 32.0;
/// 초점 판 지시선 두께 — 경로 머리 위 끝, 명령 모음 밑선 바로 아래에 겹친다.
const FOCUS_LINE_W: f32 = 2.0;
/// 열 머리·행 높이.
const COLUMN_HEADER_H: f32 = 26.0;
const ROW_H: f32 = 26.0;
/// 열 폭 — 이름 열은 판이 넓으면 남는 폭을 다 받는다.
const NAME_W: f32 = 160.0;
const DATE_W: f32 = 140.0;
const SIZE_W: f32 = 64.0;
/// 판이 좁아질 때 날짜 열이 이름 열보다 몇 배 빨리 줄어드나 — 이름이 먼저 읽혀야 한다.
const DATE_SHRINK: f32 = 4.0;
/// 날짜 열이 다 접힌 뒤에도 이름 열이 지키는 폭.
const NAME_MIN_W: f32 = 80.0;

/// 목업 항목 하나.
pub struct Entry {
    pub icon: AppIcon,
    pub name: &'static str,
    pub kind: &'static str,
    pub modified: &'static str,
    /// 폴더는 비어 있다.
    pub size: &'static str,
}

/// 판마다 같은 목업 항목.
pub const ENTRIES: &[Entry] = &[
    Entry { icon: AppIcon::Folder, name: "Archive", kind: "폴더", modified: "2026-11-28 14:02", size: "" },
    Entry { icon: AppIcon::Folder, name: "Clients", kind: "폴더", modified: "2026-11-30 09:41", size: "" },
    Entry { icon: AppIcon::Folder, name: "Reference", kind: "폴더", modified: "2026-10-12 18:20", size: "" },
    Entry { icon: AppIcon::Folder, name: "Templates", kind: "폴더", modified: "2026-09-03 11:05", size: "" },
    Entry { icon: AppIcon::FileText, name: "회의록 2026-11.md", kind: "Markdown 문서", modified: "2026-11-29 16:44", size: "12 KB" },
    Entry { icon: AppIcon::FileText, name: "budget.xlsx", kind: "Excel 통합 문서", modified: "2026-11-27 10:13", size: "84 KB" },
    Entry { icon: AppIcon::Image, name: "cover.png", kind: "PNG 이미지", modified: "2026-11-21 22:37", size: "2.4 MB" },
    Entry { icon: AppIcon::Image, name: "DSC_0412.NEF", kind: "Nikon RAW 이미지", modified: "2026-11-18 07:55", size: "28.1 MB" },
    Entry { icon: AppIcon::Music, name: "intro.flac", kind: "FLAC 오디오", modified: "2026-08-30 13:00", size: "31.7 MB" },
    Entry { icon: AppIcon::FileText, name: "README.txt", kind: "텍스트 문서", modified: "2026-07-01 09:00", size: "2 KB" },
];

pub fn file_pane(side: Side, pane: &Pane, focused: bool, cx: &Context<Workbench>) -> impl IntoElement {
    let theme = cx.theme();
    let selection = &pane.selection;
    let (icon_color, path_color) =
        if focused { (theme.primary, theme.foreground) } else { (theme.muted_foreground, theme.muted_foreground) };

    let header = h_flex()
        .flex_shrink_0()
        .h(px(PANE_HEADER_H))
        .px_3()
        .gap_2()
        .items_center()
        .text_sm()
        .child(Icon::new(AppIcon::FolderOpen).small().text_color(icon_color))
        .child(
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .text_color(path_color)
                .child(pane.location.clone()),
        );

    let column_header = columns("이름", "수정한 날짜", "크기")
        .flex_shrink_0()
        .h(px(COLUMN_HEADER_H))
        .text_xs()
        .text_color(theme.muted_foreground);

    let rows = ENTRIES.iter().enumerate().map(|(i, entry)| {
        let selected = selection.contains(i);
        let name = h_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(Icon::new(entry.icon).small().text_color(theme.muted_foreground))
            .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(entry.name));
        columns(
            name,
            div().text_color(theme.muted_foreground).child(entry.modified),
            div().text_color(theme.muted_foreground).child(entry.size),
        )
        .id((pane_id(side), i))
        .h(px(ROW_H))
        .text_sm()
        .when(selected, |row| row.bg(theme.list_active))
        .when(!selected, |row| row.hover(|style| style.bg(theme.list_hover)))
        // 판의 빈 자리 누름(고름 걷기)까지 가지 않게 여기서 멈춘다.
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                let toggle = event.modifiers.secondary(cx);
                this.click_entry(side, i, toggle, cx);
                cx.stop_propagation();
            }),
        )
    });

    v_flex()
        .relative()
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_hidden()
        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _: &MouseDownEvent, _, cx| this.click_blank(side, cx)))
        .child(header)
        .child(Divider::horizontal().in_well())
        .child(column_header)
        .child(Divider::horizontal().in_well())
        .children(rows)
        // 맨 뒤에 그려 머리 위에 얹는다.
        .when(focused, |pane| {
            pane.child(div().absolute().top_0().left_0().right_0().h(px(FOCUS_LINE_W)).bg(theme.primary))
        })
}

/// 행 id 에 섞어 쓸 판 이름.
fn pane_id(side: Side) -> &'static str {
    match side {
        Side::Left => "left-pane",
        Side::Right => "right-pane",
    }
}

/// 이름·날짜·크기 칸이 늘어선 한 줄 — 열 머리와 행이 같이 써서 칸 자리가 똑같이 계산된다(행의 아이콘은 이름 칸 안에 든다).
/// 판이 좁아지면 날짜 칸이 이름 칸보다 빨리 말줄임으로 줄고([`DATE_SHRINK`]), 날짜가 다 접히면 이름이 [`NAME_MIN_W`] 까지
/// 준다. 크기 칸은 제 폭을 지킨다 — 그래도 모자라면 판 끝에서 잘린다.
fn columns(name: impl IntoElement, date: impl IntoElement, size: impl IntoElement) -> Div {
    h_flex()
        .px_3()
        .gap_2()
        .items_center()
        .child(h_flex().flex_grow_1().flex_basis(px(NAME_W)).min_w(px(NAME_MIN_W)).overflow_hidden().child(name))
        .child(
            div()
                .w(px(DATE_W))
                .flex_shrink(DATE_SHRINK)
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(date),
        )
        .child(div().w(px(SIZE_W)).flex_shrink_0().text_right().child(size))
}
