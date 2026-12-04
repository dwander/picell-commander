//! 탭줄을 가진 창들의 명부 — 끄는 탭이 어느 창 탭줄 위에 있는지 찾을 때 본다([`super::drag`]).
//!
//! 겹친 창은 **최근에 활성화된 창이 위**라고 본다. GPUI 의 `window_stack` 은 Windows 에서 비어 있어
//! (플랫폼이 구현하지 않는다) 활성화 순서를 직접 센다.

use super::TabList;
use gpui::{AnyWindowHandle, App, Entity, Global, WeakEntity, WindowId};

#[derive(Clone)]
pub struct Host {
    pub handle: AnyWindowHandle,
    pub tabs: WeakEntity<TabList>,
    /// 마지막으로 활성화된 차례 — 클수록 위.
    stamp: u64,
}

#[derive(Default)]
struct Hosts {
    list: Vec<Host>,
    clock: u64,
}

impl Global for Hosts {}

impl Hosts {
    fn front(&self) -> Option<WindowId> {
        self.list.iter().max_by_key(|h| h.stamp).map(|h| h.handle.window_id())
    }
}

/// 새 창을 명부에 올린다 — 막 연 창이라 맨 위로 친다.
pub fn register(handle: AnyWindowHandle, tabs: &Entity<TabList>, cx: &mut App) {
    let hosts = cx.default_global::<Hosts>();
    hosts.clock += 1;
    let stamp = hosts.clock;
    hosts.list.push(Host { handle, tabs: tabs.downgrade(), stamp });
}

/// 닫힌 창을 명부에서 뺀다. 그 창이 명부에 있었으면 `Some(남은 창 수)`.
pub fn unregister(id: WindowId, cx: &mut App) -> Option<usize> {
    let hosts = cx.try_global::<Hosts>()?;
    let had = hosts.list.iter().any(|h| h.handle.window_id() == id);
    if !had {
        return None;
    }
    let hosts = cx.global_mut::<Hosts>();
    hosts.list.retain(|h| h.handle.window_id() != id);
    Some(hosts.list.len())
}

/// 창이 활성화됐다 — 겹친 창 판정에서 맨 위가 된다.
pub fn touch(id: WindowId, cx: &mut App) {
    let Some(hosts) = cx.try_global::<Hosts>() else {
        return;
    };
    // 이미 맨 위면 전역을 건드리지 않는다(쓰기만으로도 "바뀜" 으로 기록된다).
    if hosts.front() == Some(id) {
        return;
    }
    let hosts = cx.global_mut::<Hosts>();
    hosts.clock += 1;
    let stamp = hosts.clock;
    if let Some(host) = hosts.list.iter_mut().find(|h| h.handle.window_id() == id) {
        host.stamp = stamp;
    }
}

/// 맨 위 창(마지막으로 쓴 창)인가.
pub fn is_front(id: WindowId, cx: &App) -> bool {
    cx.try_global::<Hosts>().is_some_and(|hosts| hosts.front() == Some(id))
}

/// 위에 있는 창부터.
pub fn front_to_back(cx: &App) -> Vec<Host> {
    let mut list = cx.try_global::<Hosts>().map(|h| h.list.clone()).unwrap_or_default();
    list.sort_by_key(|h| std::cmp::Reverse(h.stamp));
    list
}

/// 창의 탭 목록.
pub fn tabs_of(id: WindowId, cx: &App) -> Option<Entity<TabList>> {
    cx.try_global::<Hosts>()?
        .list
        .iter()
        .find(|h| h.handle.window_id() == id)?
        .tabs
        .upgrade()
}

/// 창 핸들.
pub fn handle_of(id: WindowId, cx: &App) -> Option<AnyWindowHandle> {
    cx.try_global::<Hosts>()?.list.iter().find(|h| h.handle.window_id() == id).map(|h| h.handle)
}
