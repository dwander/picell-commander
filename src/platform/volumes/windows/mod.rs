//! [`super`] 의 Windows 구현.
//!
//! | 파일 | 맡은 일 |
//! |---|---|
//! | [`drive`] | 드라이브 문자 하나의 종류·이름·용량 |
//! | [`device`] | 장치 핸들·버스 종류 IOCTL·디스크 장치 노드 찾기·꺼내기 |
//! | [`cloud`] | Cloud Files API 동기화 루트 |
//! | [`wsl`] | WSL 배포판 |

mod cloud;
mod device;
mod drive;
mod wsl;

use crate::places::{EjectError, Place, Volume};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt as _;
use std::path::Path;
use windows::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SetThreadErrorMode, THREAD_ERROR_MODE};

pub fn volumes() -> Vec<Volume> {
    let _quiet = QuietErrors::new();
    drive::volumes()
}

pub fn cloud_folders() -> Vec<Place> {
    cloud::sync_roots()
}

pub fn linux_roots() -> Vec<Place> {
    wsl::distros()
}

pub fn eject(root: &Path) -> Result<(), EjectError> {
    device::eject(root)
}

/// NUL 로 끝나는 UTF-16 — Win32 문자열 인자.
fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

/// 버퍼 앞에서 NUL 까지 — Win32 가 채워 준 문자열.
fn from_wide(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

/// 이 스레드에서 하드웨어 오류 대화상자("드라이브에 디스크를 넣으십시오")를 막는다 — 버려지면 되돌린다. 목록은 백그라운드에서
/// 주기적으로 읽는데, 매체 없는 드라이브를 건드려 거기서 모달이 뜨면 사용자가 손쓸 방법이 없다. 프로세스 전역 `SetErrorMode` 는
/// 다른 스레드까지 바꾸므로 스레드 한정으로.
struct QuietErrors(Option<THREAD_ERROR_MODE>);

impl QuietErrors {
    fn new() -> Self {
        let mut old = THREAD_ERROR_MODE(0);
        // SAFETY: 출력 칸 하나를 넘긴다.
        let changed = unsafe { SetThreadErrorMode(SEM_FAILCRITICALERRORS, Some(&mut old)) }.is_ok();
        Self(changed.then_some(old))
    }
}

impl Drop for QuietErrors {
    fn drop(&mut self) {
        if let Some(old) = self.0 {
            // SAFETY: 바꾸기 전 값을 되돌린다.
            let _ = unsafe { SetThreadErrorMode(old, None) };
        }
    }
}
