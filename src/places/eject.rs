//! 꺼내기(안전 제거) — 한 번 해 보기와, 막혀 있으면 잠시 기다리며 다시 해 보기. OS 일은 [`crate::platform::volumes::eject`]
//! (Windows `CM_Request_Device_Eject`, macOS `diskutil eject` — picell-gpui `services/eject.rs` 를 옮겼다).
//!
//! 막혀서 나는 실패는 영구적 점유가 아니라 잠깐 뒤 풀리는 상태다(picell-gpui 실측: 가져오기를 멈춘 직후 몇 초 veto, 10초쯤이면
//! 풀린다). 한 번 실패로 포기하면 사용자에게는 "꺼내기가 그냥 안 되는 기능" 으로 보인다.

use crate::platform;
use gpui::BackgroundExecutor;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// 다시 해 보는 간격.
const RETRY_INTERVAL: Duration = Duration::from_millis(1_500);
/// 다시 해 보기를 그만두는 총 시간 — 위 실측(~10초)에 여유를 둔 값.
const RETRY_TOTAL: Duration = Duration::from_secs(15);

/// 꺼내기 실패 사유. `retryable` 이면 "누군가 붙들고 있다" 는 뜻이라 잠시 뒤 다시 해 볼 가치가 있다. 그 밖(장치를 못 찾음 등)은
/// 기다려도 달라지지 않는다.
#[derive(Clone, Debug)]
pub struct EjectError {
    /// 사람이 읽는 사유 — 알림에 그대로 싣는다. 무엇이 막는지 알아야 사용자가 손을 쓴다.
    pub reason: String,
    pub retryable: bool,
}

impl EjectError {
    /// 기다려도 달라지지 않는 실패.
    pub fn hard(reason: impl Into<String>) -> Self {
        Self { reason: reason.into(), retryable: false }
    }

    /// 누군가 막아서 난 실패 — 잠시 뒤 풀릴 수 있다.
    #[cfg_attr(not(any(target_os = "windows", target_os = "macos")), expect(dead_code, reason = "꺼내기를 못 하는 OS"))]
    pub fn busy(reason: impl Into<String>) -> Self {
        Self { reason: reason.into(), retryable: true }
    }
}

/// 한 번만 꺼내 본다(블로킹 — 백그라운드에서). 대개 여기서 끝나므로, 막혔을 때만 "꺼내는 중" 을 알리고 [`retry`] 로 넘어간다
/// — 막히지도 않았는데 진행 알림을 띄우면 알림이 두 번 뜬다.
pub fn try_once(root: &Path) -> Result<(), EjectError> {
    platform::volumes::eject(root)
}

/// 막혀 있는 동안 [`RETRY_TOTAL`] 까지 [`RETRY_INTERVAL`] 마다 다시 꺼내 본다 — [`try_once`] 가 막힌 뒤에 부른다.
pub async fn retry(root: PathBuf, executor: BackgroundExecutor) -> Result<(), EjectError> {
    let mut waited = Duration::ZERO;
    loop {
        executor.timer(RETRY_INTERVAL).await;
        waited += RETRY_INTERVAL;
        let attempt = root.clone();
        match executor.spawn(async move { try_once(&attempt) }).await {
            Err(error) if error.retryable && waited < RETRY_TOTAL => {}
            result => return result,
        }
    }
}
