//! 창 배치 기억 — 마지막으로 쓰던 창의 자리·크기·최대화를 남겨 다음 실행의 첫 창이 그대로 열린다.
//! (picell-gpui `ui::window_placement` 의 저장/복원을 이 앱의 화면 공간·여러 창에 맞춰 옮겼다.)
//!
//! - **어느 창인가** — 창이 여럿이어도 기억은 하나다. 맨 앞 창([`hosts::is_front`])의 배치만 적으므로 크롬처럼 마지막까지
//!   쓰던 창이 남는다. 맨 앞 창이 닫히면 새 맨 앞 창을 다시 잰다([`record_front`]).
//! - **무엇을 적나** — "어느 모니터의 어디" 로 적는다: 모니터의 안정 식별자([`gpui::PlatformDisplay::uuid`])와 그 모니터 왼쪽
//!   위에서의 거리(논리 px). 화면 공간 좌표 그대로 적으면 모니터 배열·배율을 바꿨을 때 엉뚱한 자리를 가리킨다.
//! - **최대화·전체화면** — 최대화는 GPUI 가 아는 복원 자리(풀면 돌아갈 자리)를 화면 공간으로 옮겨 적는다
//!   ([`platform::restore_on_screen`] — Windows GPUI 좌표는 작업 공간 좌표다). 전체화면은 되살리지 않고 **그 화면에 최대화로**
//!   적는다 — 화면을 채운 채 끈 창이 다음에 작은 창으로 열리지 않게. 복원 자리는 **그 창이 들어가기 전 모습**이다: 창마다
//!   전체화면이 아닐 때 잰 마지막 배치를 들고 있다. GPUI 의 복원 자리는 화면 반쪽에 붙인(스냅) 창이면 붙이기 전 자리라
//!   전체화면을 나가면 돌아갈 자리와 다르다. (picell-gpui 1c530505 — 맥은 확대를 최대화로 보고하지 않아 `window_bounds` 가
//!   늘 `Windowed` 이므로, 들어가기 전 모습을 그대로 적으면 맥에서는 전체화면으로 끈 창이 언제나 작은 창으로 돌아왔다.)
//! - **어느 모니터인가** — 다른 모니터로 옮기면 위치 알림이 먼저 오고 창의 모니터는 뒤에 바뀐다(GPUI `display_changed` — 그때
//!   위치 알림은 다시 안 온다). 위치 알림만 보면 "새 모니터 좌표 + 옛 모니터" 가 남으므로 모니터 알림에서도 잰다
//!   ([`super::CommanderWindow`]).
//! - **언제 쓰나** — 창을 옮기거나 크기를 바꾸고 잠시 멎으면([`SAVE_DELAY`]), 그리고 앱을 끝낼 때. 끝낼 때만 쓰면 강제로
//!   끝난 실행(개발 중 Ctrl+C, 크래시)의 배치를 잃는다. 파일 일은 백그라운드에서 한다(UI 스레드를 막지 않게).
//! - **되살릴 때** — 그 모니터가 없으면 주 모니터 가운데에, 해상도가 줄었으면 안으로 당기고 줄여서 연다
//!   ([`super::placement::fit`]) — 창이 안 보이는 자리에 뜨지 않는다.

use super::Placement;
use crate::platform;
use crate::tabs::hosts;
use gpui::{
    App, AppContext as _, Bounds, Global, Pixels, Point, Size, Task, Window, WindowBounds, WindowId, point, px, size,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

/// 저장 파일 이름. 설정이 아니라 창 상태라 따로 둔다 — 망가져도 버리고 기본 자리에 열면 그만이다.
const FILE_NAME: &str = "window.json";
/// 창이 이만큼 가만히 있으면 저장한다 — 끄는 동안 이동마다 쓰지 않게.
const SAVE_DELAY: Duration = Duration::from_millis(500);

/// 임시 파일 번호 — 앱이 여럿 떠 있거나 쓰기가 겹쳐도 남이 반쯤 쓴 파일을 바꿔 끼우지 않게 쓰기마다 이름이 다르다.
static NEXT_TEMP: AtomicU32 = AtomicU32::new(0);

/// 저장하는 창 배치.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct SavedWindow {
    /// 모니터 왼쪽 위에서 창 내용 왼쪽 위까지(논리 px). 최대화면 풀었을 때 돌아갈 자리.
    x: f32,
    y: f32,
    /// 내용 크기(논리 px).
    width: f32,
    height: f32,
    maximized: bool,
    /// 창이 있던 모니터의 안정 식별자.
    display: String,
}

#[derive(Default)]
struct LastWindow {
    current: Option<SavedWindow>,
    /// 파일에 있는 값 — 같으면 쓰지 않는다.
    on_disk: Option<SavedWindow>,
    /// 다음 저장 예약 — 새로 예약하면 앞의 것은 버려진다(취소).
    pending: Option<Task<()>>,
    /// 창마다 전체화면이 아닐 때 잰 마지막 배치 — 전체화면 창은 이걸 적는다.
    before_fullscreen: HashMap<WindowId, SavedWindow>,
}

impl Global for LastWindow {}

/// 기억을 준비한다 — 첫 창보다 먼저. 앱을 끝낼 때 마지막 배치를 쓴다(GPUI 가 그 쓰기를 잠깐 기다려 준다).
pub fn init(cx: &mut App) {
    let saved = read();
    cx.set_global(LastWindow { current: saved.clone(), on_disk: saved, ..Default::default() });
    cx.on_app_quit(|cx| {
        let write = start_save(cx);
        async move {
            if let Some(write) = write {
                write.await;
            }
        }
    })
    .detach();
}

/// 기억한 배치로 첫 창을 둘 자리. 기억이 없으면 `None`.
pub fn restored(cx: &App) -> Option<Placement> {
    cx.global::<LastWindow>().current.as_ref()?.placement(cx)
}

/// 이 창이 지금 놓인 자리 — [새 창] 이 옆에 열 때 쓴다. 화면에 안 보이는 창이면 `None`.
pub fn placement_of(window: &Window, cx: &App) -> Option<Placement> {
    measure(window, cx)?.placement(cx)
}

/// 창 배치가 바뀌었거나 창이 앞으로 나왔다 — 그 창의 전체화면 전 모습을 갱신하고, 맨 앞 창이면 기억한다.
pub fn record(window: &Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    let Some(saved) = measure(window, cx) else {
        return;
    };
    // 그대로면 전역을 건드리지 않는다(쓰기만으로도 "바뀜" 으로 기록된다).
    if !window.is_fullscreen() && cx.global::<LastWindow>().before_fullscreen.get(&id) != Some(&saved) {
        cx.global_mut::<LastWindow>().before_fullscreen.insert(id, saved.clone());
    }
    if !hosts::is_front(id, cx) || cx.global::<LastWindow>().current.as_ref() == Some(&saved) {
        return;
    }
    let pending = cx.spawn(async move |cx| {
        cx.background_executor().timer(SAVE_DELAY).await;
        let Some(write) = cx.update(start_save) else {
            return;
        };
        if let Some(saved) = write.await {
            cx.update(|cx| cx.global_mut::<LastWindow>().on_disk = Some(saved));
        }
    });
    let last = cx.global_mut::<LastWindow>();
    last.current = Some(saved);
    last.pending = Some(pending);
}

/// 맨 앞 창을 다시 잰다 — 맨 앞이던 창이 닫혔다. 남은 창이 활성화되지 않을 수도 있어(다른 앱으로 넘어감) 기다리지 않는다.
pub fn record_front(cx: &mut App) {
    if let Some(front) = hosts::front_to_back(cx).into_iter().next() {
        let _ = front.handle.update(cx, |_, window, cx| record(window, cx));
    }
}

/// 닫힌 창의 몫을 버린다.
pub fn forget(id: WindowId, cx: &mut App) {
    if cx.global::<LastWindow>().before_fullscreen.contains_key(&id) {
        cx.global_mut::<LastWindow>().before_fullscreen.remove(&id);
    }
}

/// 아직 안 쓴 배치를 백그라운드에서 파일에 쓰기 시작한다. 쓸 것이 없으면 `None`, 다 쓰면 쓴 배치를 돌려준다.
fn start_save(cx: &mut App) -> Option<Task<Option<SavedWindow>>> {
    let last = cx.global::<LastWindow>();
    let saved = last.current.clone().filter(|saved| last.on_disk.as_ref() != Some(saved))?;
    Some(cx.background_spawn(async move {
        match write(&saved) {
            Ok(()) => Some(saved),
            Err(error) => {
                eprintln!("창 배치를 저장하지 못했다: {error}");
                None
            }
        }
    }))
}

/// 창의 지금 배치. 화면에 안 보이는 창(최소화·클로킹·닫히는 중)의 좌표는 쓸 수 없는 값이라 `None`.
fn measure(window: &Window, cx: &App) -> Option<SavedWindow> {
    if !platform::is_on_screen(window) {
        return None;
    }
    let display = window.display(cx)?;
    let uuid = display.uuid().ok()?.to_string();
    let frame = platform::display_frame(display.id())?;
    let scale = platform::screen_scale(window);
    // 화면 공간에 놓인 창을 "그 모니터 왼쪽 위에서의 거리" 로.
    let at = |origin: Point<Pixels>, size: Size<Pixels>, maximized| {
        let offset = (origin - frame.origin) / scale;
        SavedWindow {
            x: offset.x.as_f32(),
            y: offset.y.as_f32(),
            width: size.width.as_f32(),
            height: size.height.as_f32(),
            maximized,
            display: uuid.clone(),
        }
    };
    // GPUI 가 아는 복원 자리(최대화·전체화면을 풀면 돌아갈 자리).
    let restore = |bounds: Bounds<Pixels>, maximized| {
        at(platform::restore_on_screen(window, bounds.origin, frame), bounds.size, maximized)
    };
    let saved = match window.window_bounds() {
        // 창 모드는 실제 자리를 잰다 — GPUI 값은 복원 자리라 화면 반쪽에 붙인(스냅) 창이면 붙이기 전 자리다.
        WindowBounds::Windowed(_) => at(platform::to_screen(window, Point::default()), window.viewport_size(), false),
        WindowBounds::Maximized(bounds) => restore(bounds, true),
        // 전체화면은 되살리지 않는다 — 그 화면에 최대화로, 풀면 이 창이 들어가기 전 모습으로. 그 모습을 못 쟀거나 그 사이
        // 모니터를 옮겼으면 GPUI 의 복원 자리로.
        WindowBounds::Fullscreen(bounds) => {
            let id = window.window_handle().window_id();
            let before = cx.global::<LastWindow>().before_fullscreen.get(&id).filter(|before| before.display == uuid);
            before.cloned().unwrap_or_else(|| restore(bounds, false)).leaving_fullscreen()
        }
    };
    saved.is_usable().then_some(saved)
}

impl SavedWindow {
    /// 크기가 없는 배치는 위치까지 믿을 수 없다 — 파일은 바깥 입력이다.
    fn is_usable(&self) -> bool {
        self.width > 0.0 && self.height > 0.0
    }

    /// 전체화면 창으로 남길 배치 — `self`(들어가기 전 모습)를 복원 자리로 둔 최대화.
    fn leaving_fullscreen(self) -> Self {
        Self { maximized: true, ..self }
    }

    /// 지금 연결된 모니터에서 창을 둘 자리. 그 모니터가 없으면 주 모니터 가운데(크기는 그대로).
    fn placement(&self, cx: &App) -> Option<Placement> {
        let wanted = size(px(self.width), px(self.height));
        let frame = cx
            .displays()
            .into_iter()
            .find(|display| display.uuid().is_ok_and(|uuid| uuid.to_string() == self.display))
            .and_then(|display| platform::display_frame(display.id()));
        let Some(frame) = frame else {
            return Some(Placement { maximized: self.maximized, ..Placement::centered(wanted, cx)? });
        };
        let anchor = frame.center();
        let origin = frame.origin + point(px(self.x), px(self.y)) * platform::display_scale_at(anchor);
        Some(Placement { origin, size: wanted, anchor, maximized: self.maximized })
    }
}

fn file_path() -> PathBuf {
    crate::data_dir::data_dir().join(FILE_NAME)
}

/// 저장된 배치. 없거나 읽을 수 없으면 `None` — 기본 자리에 열고 다음 저장이 덮어쓴다.
fn read() -> Option<SavedWindow> {
    let bytes = std::fs::read(file_path()).ok()?;
    serde_json::from_slice::<SavedWindow>(&bytes).ok().filter(SavedWindow::is_usable)
}

/// 임시 파일에 쓰고 바꿔 끼운다 — 쓰다 끝나도 앞의 배치가 남는다.
fn write(saved: &SavedWindow) -> io::Result<()> {
    let path = file_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let number = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_extension(format!("json.{}-{number}.tmp", std::process::id()));
    let written = std::fs::write(&temp, serde_json::to_vec_pretty(saved)?).and_then(|()| std::fs::rename(&temp, &path));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(width: f32, height: f32) -> SavedWindow {
        SavedWindow { x: -12.5, y: 33.333_332, width, height, maximized: true, display: "모니터".into() }
    }

    #[test]
    fn saved_window_round_trips_exactly() {
        let window = saved(1180.0, 760.4);
        let json = serde_json::to_vec_pretty(&window).unwrap();
        assert_eq!(serde_json::from_slice::<SavedWindow>(&json).unwrap(), window);
    }

    #[test]
    fn fullscreen_is_saved_as_maximized_over_the_size_before_it() {
        let before = SavedWindow { maximized: false, ..saved(1180.0, 760.0) };
        let left = before.clone().leaving_fullscreen();
        assert!(left.maximized);
        assert_eq!((left.x, left.y, left.width, left.height), (before.x, before.y, before.width, before.height));
        assert_eq!(left.display, before.display);
        // 최대화에서 들어간 전체화면도 최대화 그대로.
        assert!(saved(1180.0, 760.0).leaving_fullscreen().maximized);
    }

    #[test]
    fn sizeless_window_is_not_usable() {
        assert!(saved(800.0, 600.0).is_usable());
        assert!(!saved(-16.0, -8.0).is_usable());
        assert!(!saved(800.0, 0.0).is_usable());
    }
}
