//! 판 하나의 고른 항목 — 순수 상태(규칙 7). 항목은 판 목록의 자리 번호로 든다.

use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    items: BTreeSet<usize>,
}

impl Selection {
    /// 항목을 눌렀다 — 그 항목만 고른다. `toggle`(Ctrl·⌘ 누름)이면 다른 고름은 두고 그 항목만 넣고 뺀다.
    pub fn click(&mut self, index: usize, toggle: bool) {
        if !toggle {
            self.items.clear();
            self.items.insert(index);
        } else if !self.items.remove(&index) {
            self.items.insert(index);
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn contains(&self, index: usize) -> bool {
        self.items.contains(&index)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// 꼭 하나만 골랐으면 그 항목 — 미리보기가 보여 줄 것.
    pub fn single(&self) -> Option<usize> {
        match self.items.len() {
            1 => self.items.first().copied(),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_selects_only_that_item() {
        let mut selection = Selection::default();
        selection.click(2, false);
        selection.click(5, false);
        assert_eq!(selection.len(), 1);
        assert_eq!(selection.single(), Some(5));
    }

    #[test]
    fn toggle_adds_and_removes_keeping_others() {
        let mut selection = Selection::default();
        selection.click(2, false);
        selection.click(5, true);
        assert!(selection.contains(2) && selection.contains(5));
        assert_eq!(selection.single(), None);
        selection.click(2, true);
        assert_eq!(selection.single(), Some(5));
        selection.click(5, true);
        assert_eq!(selection.len(), 0);
    }

    #[test]
    fn clear_empties() {
        let mut selection = Selection::default();
        selection.click(1, false);
        selection.clear();
        assert_eq!(selection, Selection::default());
    }
}
