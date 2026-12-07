//! 판 하나 — 경로 머리·열 머리·항목 행 (프로토타입: 항목은 목업). 열(이름·수정한 날짜·유형·크기)의 폭과 끌어 맞추기는
//! [`super::columns`]. 행은 세로로 스크롤하고, 오른쪽 스크롤 막대 자리는 넘치지 않아도 늘 비워 둔다 — 막대가 나타나고 사라질 때
//! 열이 흔들리지 않게.
//!
//! 판을 누르면 그 판이 초점을 받는다 — 빈 자리면 고름을 걷고, 행이면 그 항목을 고른다(Ctrl·⌘ 는 넣고 빼기).
//! 초점 판은 경로 머리 위 끝에 강조색 굵은 선(명령 모음 밑선 위에 겹친다)이 서고, 폴더 아이콘이 강조색·경로가 본문 글자색이 된다.

use super::Workbench;
use crate::assets::AppIcon;
use crate::ui::divider::Divider;
use crate::ui::thin_scrollbar::{SCROLLBAR_LANE, thin_scrollbar};
use crate::workspace::{Pane, Side};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};

/// 판 머리(경로) 높이 — 오른쪽 패널 머리도 이 높이라 머리 밑 구분선이 한 줄로 이어진다.
pub const PANE_HEADER_H: f32 = 32.0;
/// 초점 판 지시선 두께 — 경로 머리 위 끝, 명령 모음 밑선 바로 아래에 겹친다.
const FOCUS_LINE_W: f32 = 2.0;
/// 행 높이.
const ROW_H: f32 = 26.0;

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

pub fn file_pane(side: Side, pane: &Pane, focused: bool, this: &Workbench, cx: &Context<Workbench>) -> impl IntoElement {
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

    let rows = ENTRIES.iter().enumerate().map(|(i, entry)| {
        let selected = selection.contains(i);
        let name = h_flex()
            .flex_1()
            .min_w_0()
            .gap_2()
            .child(Icon::new(entry.icon).small().text_color(theme.muted_foreground))
            .child(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().child(entry.name));
        let muted = |text: &'static str| div().text_color(theme.muted_foreground).child(text).into_any_element();
        this.columns
            .cells(side, name, [muted(entry.modified), muted(entry.kind), muted(entry.size)])
            .id((ids(side).row, i))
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
        .child(this.column_header(side, cx))
        .child(Divider::horizontal().in_well())
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    v_flex()
                        .id(ids(side).list)
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(this.pane_scroll(side))
                        .pr(px(SCROLLBAR_LANE))
                        .children(rows),
                )
                .child(thin_scrollbar(ids(side).scrollbar, this.pane_scroll(side))),
        )
        // 맨 뒤에 그려 머리 위에 얹는다.
        .when(focused, |pane| {
            pane.child(div().absolute().top_0().left_0().right_0().h(px(FOCUS_LINE_W)).bg(theme.primary))
        })
}

/// 판마다 다른 요소 id — 판이 둘이라 형제 요소 id 가 겹치지 않게.
struct PaneIds {
    /// 행 id 의 앞머리(뒤에 행 번호).
    row: &'static str,
    /// 행 목록(스크롤 자리).
    list: &'static str,
    scrollbar: &'static str,
}

fn ids(side: Side) -> PaneIds {
    match side {
        Side::Left => PaneIds { row: "left-pane", list: "left-pane-list", scrollbar: "left-pane-scrollbar" },
        Side::Right => PaneIds { row: "right-pane", list: "right-pane-list", scrollbar: "right-pane-scrollbar" },
    }
}
