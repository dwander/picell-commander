//! 작업대 — 본문 가운데의 파일 작업 칸. 본문에 파인 우물 한 덩어리(`theme.colors.list` — [`crate::theme`]) 안에 위에서부터:
//!
//! - **명령 모음** — 고른 항목에 하는 파일 작업 단추, 오른쪽에 보기 방식과 오른쪽 패널 토글.
//! - **판 줄** — 왼쪽 판 | 오른쪽 판 | 열린 오른쪽 패널들(선반·미리보기).
//! - **상태줄** — 초점 판의 항목 수·고른 수.
//!
//! 칸 사이는 우물 안 구분선([`Divider::in_well`]) 한 줄씩이고 칸끼리 여백을 두지 않는다 — 둘레 여백은 감싸는 쪽이 준다
//! ([`super::GUTTER`]).
//!
//! | 파일 | 맡은 일 |
//! |---|---|
//! | [`file_pane`](mod@file_pane) | 판 하나 — 경로 머리·열 머리·항목 행 (목업 항목) |
//! | [`columns`] | 판 목록 열 — 칸 배치, 열 머리 구분선 끌기, 열 폭 기억 |
//! | [`side_panel`](mod@side_panel) | 오른쪽 패널의 종류와 틀(머리·닫기·빈 상태) |
//! | [`split`] | 칸 너비 — 두 판 사이·패널 가장자리 끌기(두 판 같은 폭에서 멈춤), 너비 기억 |
//! | [`shelf`] | 선반 패널 몸통 |
//! | [`preview`] | 미리보기 패널 몸통 |
//! | [`command_bar`](mod@command_bar) | 명령 모음 |
//! | [`status_bar`](mod@status_bar) | 상태줄 |
//!
//! 판 상태(판마다 위치·고른 항목, 초점 판)는 작업공간 모델에 있다([`crate::workspace::Panes`]) — 탭마다 따로고, 탭을 다른
//! 창으로 옮겨도 따라간다. 이 뷰는 보여 줄 작업공간의 판 엔티티를 render 에서 읽으므로 판이 바뀌면 다시 그려진다. 열린 오른쪽
//! 패널과 칸 너비는 창마다 이 뷰가 든다 — 패널 토글·끌기는 작업대만 다시 그린다. 둘 다 바꾸면 기억해 새 창·다음 실행이 이어받는다.

mod columns;
mod command_bar;
mod file_pane;
mod preview;
mod shelf;
mod side_panel;
mod split;
mod status_bar;

use crate::ui::divider::Divider;
use crate::ui::layout_memory;
use crate::workspace::{Panes, Side};
use columns::Columns;
use command_bar::command_bar;
use file_pane::{ENTRIES, file_pane};
use gpui::prelude::FluentBuilder as _;
use gpui::{App, Context, Entity, IntoElement, ParentElement as _, Render, ScrollHandle, Styled as _, Window, px};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};
use side_panel::{SidePanel, side_panel};
use split::{Widths, remember_panels, remembered_panels};
use status_bar::status_bar;
use std::collections::BTreeSet;

/// 작업대 모서리.
const RADIUS: f32 = 8.0;

pub struct Workbench {
    /// 보여 줄 작업공간의 두 판 — 창의 본문이 보여 주는 작업공간의 것([`crate::app::CommanderWindow`] 이 알려 준다).
    panes: Option<Entity<Panes>>,
    /// 열린 오른쪽 패널 — 창마다, 기억한 것으로 시작한다. 판 옆에 [`SidePanel::ALL`] 차례로 선다.
    panels: BTreeSet<SidePanel>,
    /// 두 판의 나눔과 패널 폭 — 창마다, 기억한 너비로 시작한다.
    widths: Widths,
    /// 판 목록 열 폭 — 창마다·판마다, 기억한 폭으로 시작한다.
    columns: Columns,
    /// 판 목록 스크롤 — [`Side`] 차례.
    scroll: [ScrollHandle; 2],
}

impl Workbench {
    pub fn new(panes: Option<Entity<Panes>>, cx: &App) -> Self {
        let layout = layout_memory::layout(cx);
        Self {
            panes,
            panels: remembered_panels(layout),
            widths: Widths::remembered(layout),
            columns: Columns::remembered(layout.left_columns, layout.right_columns),
            scroll: Default::default(),
        }
    }

    /// 판 목록의 스크롤.
    fn pane_scroll(&self, side: Side) -> &ScrollHandle {
        &self.scroll[side.index()]
    }

    /// 보여 줄 작업공간이 바뀌었다.
    pub fn show(&mut self, panes: Option<Entity<Panes>>, cx: &mut Context<Self>) {
        if panes != self.panes {
            self.panes = panes;
            cx.notify();
        }
    }

    /// 판의 항목을 눌렀다 — 그 판이 초점을 받고 항목을 고른다.
    fn click_entry(&mut self, side: Side, index: usize, toggle: bool, cx: &mut Context<Self>) {
        self.update_panes(cx, |panes| panes.click_entry(side, index, toggle));
    }

    /// 판의 빈 자리를 눌렀다 — 그 판이 초점을 받고 고름을 걷는다.
    fn click_blank(&mut self, side: Side, cx: &mut Context<Self>) {
        self.update_panes(cx, |panes| panes.click_blank(side));
    }

    /// 판 상태를 바꾼다 — 그 엔티티를 읽는 뷰(작업대·도구줄)가 다시 그려진다.
    fn update_panes(&self, cx: &mut Context<Self>, change: impl FnOnce(&mut Panes)) {
        if let Some(panes) = &self.panes {
            panes.update(cx, |panes, cx| {
                change(panes);
                cx.notify();
            });
        }
    }

    fn toggle_panel(&mut self, panel: SidePanel, cx: &mut Context<Self>) {
        if !self.panels.remove(&panel) {
            self.panels.insert(panel);
        }
        remember_panels(&self.panels, cx);
        cx.notify();
    }
}

impl Render for Workbench {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        // 판 줄과 상태줄 — 보여 줄 작업공간이 없으면(창의 마지막 탭을 끄는 동안) 명령 모음만 남는다.
        let contents = self.panes.as_ref().map(|panes| {
            let panes = panes.read(cx);
            let focused = panes.focused_pane();
            let pane = |side: Side| file_pane(side, panes.pane(side), side == panes.focused(), self, cx).into_any_element();
            let divider = || Divider::vertical().in_well().into_any_element();
            let panels = self.panels.iter().map(|&panel| {
                let body = match panel {
                    SidePanel::Shelf => shelf::shelf(cx),
                    SidePanel::Preview => {
                        let selection = &focused.selection;
                        preview::preview(selection.len(), selection.single().map(|i| &ENTRIES[i]), cx)
                    }
                };
                let panel_body = side_panel(panel, body, cx).into_any_element();
                self.panel_slot(panel, divider(), panel_body, cx)
            });
            let row = h_flex()
                .flex_1()
                .min_h_0()
                .child(self.panes_area(pane(Side::Left), pane(Side::Right), divider(), cx))
                .children(panels);
            let row = self.with_panel_listeners(row, cx);
            let status =
                status_bar(focused.folder_name().to_string().into(), ENTRIES.len(), focused.selection.len(), cx);
            (row, status)
        });

        v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .rounded(px(RADIUS))
            .border_1()
            .border_color(theme.border)
            // `theme.list` 은 Kit 목록 설정(같은 이름의 필드가 색을 가린다) — 색은 `colors` 에서.
            .bg(theme.colors.list)
            .overflow_hidden()
            .child(command_bar(&self.panels, cx))
            .child(Divider::horizontal().in_well())
            .when_some(contents, |well, (row, status)| {
                well.child(row).child(Divider::horizontal().in_well()).child(status)
            })
    }
}
