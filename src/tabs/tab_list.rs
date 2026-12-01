//! 창 하나의 탭 순서와 고른 탭 — 순수 상태(규칙 7). 창마다 `Entity<TabList>` 로 들고, 탭줄·본문이 읽는다.

use crate::workspace::WorkspaceId;

#[derive(Clone, Debug, Default)]
pub struct TabList {
    tabs: Vec<WorkspaceId>,
    active: Option<WorkspaceId>,
}

impl TabList {
    pub fn new(tabs: Vec<WorkspaceId>, active: Option<WorkspaceId>) -> Self {
        let active = active.filter(|a| tabs.contains(a)).or_else(|| tabs.first().copied());
        Self { tabs, active }
    }

    pub fn tabs(&self) -> &[WorkspaceId] {
        &self.tabs
    }

    pub fn active(&self) -> Option<WorkspaceId> {
        self.active
    }

    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    pub fn index_of(&self, id: WorkspaceId) -> Option<usize> {
        self.tabs.iter().position(|t| *t == id)
    }

    /// 탭을 고른다. 바뀌었으면 `true`.
    pub fn activate(&mut self, id: WorkspaceId) -> bool {
        if self.active == Some(id) || !self.tabs.contains(&id) {
            return false;
        }
        self.active = Some(id);
        true
    }

    /// `index` 자리에 탭을 넣고 고른다(끝을 넘으면 맨 뒤).
    pub fn insert(&mut self, index: usize, id: WorkspaceId) {
        self.tabs.retain(|t| *t != id);
        let index = index.min(self.tabs.len());
        self.tabs.insert(index, id);
        self.active = Some(id);
    }

    /// 탭을 뺀다. 고른 탭이 빠지면 같은 자리(없으면 왼쪽) 탭을 고른다 — 브라우저 탭과 같다.
    pub fn remove(&mut self, id: WorkspaceId) -> bool {
        let Some(index) = self.index_of(id) else {
            return false;
        };
        self.tabs.remove(index);
        if self.active == Some(id) {
            self.active = Self::neighbor(&self.tabs, index);
        }
        true
    }

    /// 탭을 `index` 자리로 옮긴다 — `index` 는 옮긴 뒤의 자리.
    pub fn move_to(&mut self, id: WorkspaceId, index: usize) {
        let Some(from) = self.index_of(id) else {
            return;
        };
        self.tabs.remove(from);
        let index = index.min(self.tabs.len());
        self.tabs.insert(index, id);
    }

    /// 칸 `index` 의 탭이 사라졌을 때 대신 고를 탭 — 같은 자리, 없으면 왼쪽.
    pub fn neighbor(tabs: &[WorkspaceId], index: usize) -> Option<WorkspaceId> {
        tabs.get(index).or_else(|| tabs.last()).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::WorkspaceId;

    fn ids(n: u64) -> Vec<WorkspaceId> {
        (0..n).map(WorkspaceId::for_test).collect()
    }

    #[test]
    fn removing_active_selects_right_then_left_neighbor() {
        let t = ids(3);
        let mut list = TabList::new(t.clone(), Some(t[1]));
        list.remove(t[1]);
        assert_eq!(list.active(), Some(t[2]));
        list.remove(t[2]);
        assert_eq!(list.active(), Some(t[0]));
        list.remove(t[0]);
        assert_eq!(list.active(), None);
        assert!(list.is_empty());
    }

    #[test]
    fn move_to_places_tab_at_final_index() {
        let t = ids(4);
        let mut list = TabList::new(t.clone(), None);
        list.move_to(t[0], 2);
        assert_eq!(list.tabs(), &[t[1], t[2], t[0], t[3]]);
        list.move_to(t[3], 0);
        assert_eq!(list.tabs(), &[t[3], t[1], t[2], t[0]]);
        list.move_to(t[1], 99);
        assert_eq!(list.tabs(), &[t[3], t[2], t[0], t[1]]);
    }

    #[test]
    fn insert_activates_and_dedups() {
        let t = ids(3);
        let mut list = TabList::new(vec![t[0], t[1]], Some(t[0]));
        list.insert(1, t[2]);
        assert_eq!(list.tabs(), &[t[0], t[2], t[1]]);
        assert_eq!(list.active(), Some(t[2]));
        list.insert(0, t[1]);
        assert_eq!(list.tabs(), &[t[1], t[0], t[2]]);
    }
}
