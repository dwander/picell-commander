//! 작업공간 — 탭 하나가 들고 있는 "지금 보고 있는 자리". 탭이 다른 창으로 옮겨 가도 작업공간은 그대로
//! 따라가므로, 창이 아니라 앱 전역 저장소([`WorkspaceStore`])에 산다. 창은 작업공간 id 의 순서만 든다
//! ([`crate::tabs::TabList`]).
//!
//! 프로토타입이라 위치는 실제 폴더가 아니라 목업 경로다.

use gpui::{App, Global, SharedString};
use std::collections::HashMap;

/// 작업공간 식별자 — 앱이 켜져 있는 동안 유일하다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorkspaceId(u64);

impl WorkspaceId {
    /// 요소 id 에 섞어 쓸 정수값.
    pub fn as_u64(self) -> u64 {
        self.0
    }

    #[cfg(test)]
    pub fn for_test(raw: u64) -> Self {
        Self(raw)
    }
}

/// 작업공간 하나.
#[derive(Clone, Debug)]
pub struct Workspace {
    /// 탭에 보이는 이름 — 위치의 마지막 폴더 이름.
    pub title: SharedString,
    /// 보고 있는 위치(목업).
    pub location: SharedString,
}

/// 새 작업공간이 차례로 받는 목업 위치 — (탭 이름, 경로).
const SAMPLE_LOCATIONS: &[(&str, &str)] = &[
    ("문서", r"C:\Users\Public\Documents"),
    ("다운로드", r"C:\Users\Public\Downloads"),
    ("사진", r"D:\Photos\2026"),
    ("프로젝트", r"D:\projects"),
    ("음악", r"C:\Users\Public\Music"),
    ("Program Files", r"C:\Program Files"),
    ("백업", r"E:\Backup"),
];

/// 앱 전역 작업공간 저장소.
#[derive(Default)]
pub struct WorkspaceStore {
    next: u64,
    items: HashMap<WorkspaceId, Workspace>,
}

impl Global for WorkspaceStore {}

impl WorkspaceStore {
    /// 새 작업공간을 만들고 id 를 돌려준다. 위치는 목업 목록을 차례로 돈다.
    pub fn create(cx: &mut App) -> WorkspaceId {
        let store = cx.default_global::<Self>();
        let id = WorkspaceId(store.next);
        let (title, location) = SAMPLE_LOCATIONS[store.next as usize % SAMPLE_LOCATIONS.len()];
        store.next += 1;
        store.items.insert(
            id,
            Workspace { title: title.into(), location: location.into() },
        );
        id
    }

    /// 작업공간을 지운다 — 탭을 닫을 때.
    pub fn remove(id: WorkspaceId, cx: &mut App) {
        cx.default_global::<Self>().items.remove(&id);
    }

    /// 탭에 보일 이름 — 없으면 빈 이름.
    pub fn title(id: WorkspaceId, cx: &App) -> SharedString {
        Self::get(id, cx).map(|w| w.title.clone()).unwrap_or_default()
    }

    /// id 로 작업공간을 찾는다.
    pub fn get(id: WorkspaceId, cx: &App) -> Option<&Workspace> {
        cx.try_global::<Self>()?.items.get(&id)
    }
}
