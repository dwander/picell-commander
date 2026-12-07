//! 작업공간의 두 판 — 판마다 위치와 고른 항목, 그리고 초점 판. 순수 상태(규칙 7).
//!
//! 작업공간마다 `Entity<Panes>` 로 든다([`super::Workspace::panes`]) — 판을 누를 때마다 바뀌므로 저장소 전역과 떼어,
//! 이걸 읽는 뷰(작업대·도구줄)만 다시 그리게 한다. 전역에 두면 바뀔 때마다 작업공간 이름을 읽는 모든 창의 탭줄까지 다시 그린다.

use super::selection::Selection;
use gpui::SharedString;

/// 판 자리.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    /// 판마다 하나씩 드는 배열의 자리.
    pub fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
        }
    }
}

/// 판 하나.
#[derive(Clone, Debug)]
pub struct Pane {
    /// 보고 있는 위치(목업).
    pub location: SharedString,
    pub selection: Selection,
}

impl Pane {
    fn at(location: SharedString) -> Self {
        Self { location, selection: Selection::default() }
    }

    /// 위치의 마지막 폴더 이름 — 드라이브 뿌리면 드라이브 이름(`C:`), 조각이 없는 맥 루트는 위치 그대로(`/`).
    pub fn folder_name(&self) -> &str {
        self.location.rsplit(['\\', '/']).find(|s| !s.is_empty()).unwrap_or(&self.location)
    }
}

#[derive(Clone, Debug)]
pub struct Panes {
    /// [`Side::index`] 차례.
    panes: [Pane; 2],
    focused: Side,
}

impl Panes {
    /// 왼쪽 판이 초점을 받은 채로 시작한다.
    pub fn new(left: SharedString, right: SharedString) -> Self {
        Self { panes: [Pane::at(left), Pane::at(right)], focused: Side::Left }
    }

    pub fn pane(&self, side: Side) -> &Pane {
        &self.panes[side.index()]
    }

    pub fn focused(&self) -> Side {
        self.focused
    }

    pub fn focused_pane(&self) -> &Pane {
        self.pane(self.focused)
    }

    /// 판의 항목을 눌렀다 — 그 판이 초점을 받고 항목을 고른다. `toggle`(Ctrl·⌘ 누름)이면 그 항목만 넣고 뺀다.
    pub fn click_entry(&mut self, side: Side, index: usize, toggle: bool) {
        self.focused = side;
        self.panes[side.index()].selection.click(index, toggle);
    }

    /// 판의 빈 자리를 눌렀다 — 그 판이 초점을 받고 고름을 걷는다.
    pub fn click_blank(&mut self, side: Side) {
        self.focused = side;
        self.panes[side.index()].selection.clear();
    }

    /// 초점 판이 다른 자리로 간다(사이드바 항목을 눌렀다) — 고름은 걷는다. 이미 거기면 아무것도 바꾸지 않고 `false`.
    pub fn navigate(&mut self, location: SharedString) -> bool {
        let pane = &mut self.panes[self.focused.index()];
        if pane.location == location {
            return false;
        }
        *pane = Pane::at(location);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panes() -> Panes {
        Panes::new(r"C:\Users\Public\Documents".into(), r"D:\".into())
    }

    #[test]
    fn starts_focused_on_left_with_nothing_selected() {
        let panes = panes();
        assert_eq!(panes.focused(), Side::Left);
        assert_eq!(panes.pane(Side::Left).selection.len(), 0);
        assert_eq!(panes.pane(Side::Right).selection.len(), 0);
    }

    #[test]
    fn clicking_an_entry_focuses_that_pane_and_keeps_the_other_selection() {
        let mut panes = panes();
        panes.click_entry(Side::Left, 3, false);
        panes.click_entry(Side::Right, 1, false);
        assert_eq!(panes.focused(), Side::Right);
        assert_eq!(panes.focused_pane().selection.single(), Some(1));
        assert_eq!(panes.pane(Side::Left).selection.single(), Some(3));
    }

    #[test]
    fn clicking_blank_clears_only_that_pane() {
        let mut panes = panes();
        panes.click_entry(Side::Left, 3, false);
        panes.click_entry(Side::Right, 1, false);
        panes.click_blank(Side::Left);
        assert_eq!(panes.focused(), Side::Left);
        assert_eq!(panes.pane(Side::Left).selection.len(), 0);
        assert_eq!(panes.pane(Side::Right).selection.single(), Some(1));
    }

    #[test]
    fn navigate_moves_only_the_focused_pane_and_clears_its_selection() {
        let mut panes = panes();
        panes.click_entry(Side::Left, 3, false);
        panes.click_entry(Side::Right, 1, false);
        assert!(panes.navigate(r"E:\".into()));
        assert_eq!(panes.pane(Side::Right).location.as_ref(), r"E:\");
        assert_eq!(panes.pane(Side::Right).selection.len(), 0);
        assert_eq!(panes.pane(Side::Left).selection.single(), Some(3), "다른 판은 그대로");
        assert!(!panes.navigate(r"E:\".into()), "같은 자리면 바뀐 게 없다");
    }

    #[test]
    fn folder_name_is_last_segment() {
        let panes = panes();
        assert_eq!(panes.pane(Side::Left).folder_name(), "Documents");
        assert_eq!(panes.pane(Side::Right).folder_name(), "D:");
        assert_eq!(Pane::at("/".into()).folder_name(), "/");
    }
}
