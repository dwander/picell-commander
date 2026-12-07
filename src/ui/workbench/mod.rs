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
//! | [`selection`] | 판 하나의 고른 항목 (순수 상태) |
//! | [`file_pane`](mod@file_pane) | 판 하나 — 경로 머리·열 머리·항목 행 (목업 항목) |
//! | [`side_panel`](mod@side_panel) | 오른쪽 패널의 종류와 틀(머리·닫기·빈 상태) |
//! | [`shelf`] | 선반 패널 몸통 |
//! | [`preview`] | 미리보기 패널 몸통 |
//! | [`command_bar`](mod@command_bar) | 명령 모음 |
//! | [`status_bar`](mod@status_bar) | 상태줄 |
//!
//! 상태(초점 판·고른 항목·열린 패널)는 창마다 이 뷰가 든다 — 단추·행을 눌러도 작업대만 다시 그린다. 실제 파일 목록이 붙으면
//! 판 상태(위치·고른 항목)는 탭마다 따로여야 하므로 작업공간 모델([`crate::workspace`])로 옮긴다.

mod command_bar;
mod file_pane;
mod preview;
mod selection;
mod shelf;
mod side_panel;
mod status_bar;

use crate::ui::divider::Divider;
use crate::workspace::{WorkspaceId, WorkspaceStore};
use command_bar::command_bar;
use file_pane::{ENTRIES, file_pane};
use gpui::{Context, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Window, px};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};
use selection::Selection;
use side_panel::{SidePanel, side_panel};
use status_bar::status_bar;
use std::collections::BTreeSet;

/// 작업대 모서리.
const RADIUS: f32 = 8.0;
/// 오른쪽 판의 목업 위치.
const SECOND_PANE_LOCATION: &str = r"D:\Shared";

/// 판 자리.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

impl Side {
    fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
        }
    }

    /// 요소 id 에 섞어 쓸 이름.
    fn id(self) -> &'static str {
        match self {
            Self::Left => "left-pane",
            Self::Right => "right-pane",
        }
    }
}

pub struct Workbench {
    /// 보여 줄 작업공간 — 창의 본문이 보여 주는 것([`crate::app::CommanderWindow`] 이 알려 준다).
    workspace: Option<WorkspaceId>,
    /// 판마다 고른 항목 — [`Side::index`] 차례.
    selections: [Selection; 2],
    focused: Side,
    /// 열린 오른쪽 패널 — 판 옆에 [`SidePanel::ALL`] 차례로 선다.
    panels: BTreeSet<SidePanel>,
}

impl Workbench {
    pub fn new(workspace: Option<WorkspaceId>) -> Self {
        Self { workspace, selections: Default::default(), focused: Side::Left, panels: BTreeSet::new() }
    }

    /// 보여 줄 작업공간이 바뀌었다 — 고른 항목은 앞 작업공간의 것이라 걷는다.
    pub fn show(&mut self, workspace: Option<WorkspaceId>, cx: &mut Context<Self>) {
        if workspace != self.workspace {
            self.workspace = workspace;
            self.selections = Default::default();
            cx.notify();
        }
    }

    /// 판의 항목을 눌렀다 — 그 판이 초점을 받고 항목을 고른다.
    fn click_entry(&mut self, side: Side, index: usize, toggle: bool, cx: &mut Context<Self>) {
        self.focused = side;
        self.selections[side.index()].click(index, toggle);
        cx.notify();
    }

    /// 판의 빈 자리를 눌렀다 — 그 판이 초점을 받고 고름을 걷는다.
    fn click_blank(&mut self, side: Side, cx: &mut Context<Self>) {
        self.focused = side;
        self.selections[side.index()].clear();
        cx.notify();
    }

    fn toggle_panel(&mut self, panel: SidePanel, cx: &mut Context<Self>) {
        if !self.panels.remove(&panel) {
            self.panels.insert(panel);
        }
        cx.notify();
    }

    fn location(&self, side: Side, cx: &Context<Self>) -> SharedString {
        match side {
            Side::Left => self
                .workspace
                .and_then(|id| WorkspaceStore::get(id, cx))
                .map(|workspace| workspace.location.clone())
                .unwrap_or_default(),
            Side::Right => SECOND_PANE_LOCATION.into(),
        }
    }
}

impl Render for Workbench {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let focused = &self.selections[self.focused.index()];

        let pane = |side: Side| {
            file_pane(side, self.location(side, cx), side == self.focused, &self.selections[side.index()], cx)
        };
        let panels = self.panels.iter().map(|&panel| {
            let body = match panel {
                SidePanel::Shelf => shelf::shelf(cx),
                SidePanel::Preview => preview::preview(focused.len(), focused.single().map(|i| &ENTRIES[i]), cx),
            };
            h_flex().h_full().child(Divider::vertical().in_well()).child(side_panel(panel, body, cx))
        });

        let location = self.location(self.focused, cx);
        let folder = location.rsplit(['\\', '/']).find(|s| !s.is_empty()).unwrap_or_default().to_string();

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
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .child(pane(Side::Left))
                    .child(Divider::vertical().in_well())
                    .child(pane(Side::Right))
                    .children(panels),
            )
            .child(Divider::horizontal().in_well())
            .child(status_bar(folder.into(), ENTRIES.len(), focused.len(), cx))
    }
}
