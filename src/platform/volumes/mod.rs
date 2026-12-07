//! 볼륨·클라우드 façade (규칙 12) — 사이드바 목록([`crate::places`])이 OS 에 묻는 일. 모두 블로킹이라 백그라운드에서 부른다.
//!
//! 드라이브 감지·종류 가르기·꺼내기는 picell-gpui(`services/folder.rs`·`eject.rs`·`mac_fs.rs`)에서 옮겼다 — 실제 USB·SD·카드
//! 리더·클라우드 가상 드라이브로 다듬어 온 판정이다.
//!
//! - Windows: 드라이브 문자마다 `GetDriveTypeW` 로 네트워크·광학을 가르고, 고정·이동식은 장치에 버스 종류를 물어(IOCTL)
//!   USB·SD·내장을 가른다 — `DRIVE_REMOVABLE` 표시는 믿지 않는다(USB 외장 SSD 는 고정으로, 일부 내장 리더는 이동식으로 온다).
//!   꺼내기는 탐색기의 "하드웨어 안전하게 제거" 처럼 볼륨이 아니라 **장치**(디스크의 부모 노드)를 꺼낸다.
//! - macOS: 부팅 디스크와 `/Volumes` 아래 볼륨, 종류는 DiskArbitration 설명 사전. 꺼내기는 `diskutil eject`.
//!
//! 네트워크 볼륨은 **서버에 묻지 않는다** — 응답 없는 서버는 한 번에 수십 초를 막는다(picell-gpui 실측). 그래서 이름은 연결
//! 표에서 읽고 용량은 없다.

use crate::places::{EjectError, Place, Volume};
use std::path::Path;

/// 지금 붙어 있는 드라이브 — Windows 는 드라이브 문자 차례, macOS 는 부팅 디스크가 맨 앞이고 나머지는 이름 차례.
pub fn volumes() -> Vec<Volume> {
    imp::volumes()
}

/// 지금 등록된 클라우드 동기화 폴더 — Windows 는 Cloud Files API 의 동기화 루트(OneDrive 가 맨 앞), macOS 는 iCloud Drive 와
/// File Provider(`~/Library/CloudStorage`). 앱을 지우면 등록이 빠지므로 목록에서도 빠진다.
pub fn cloud_folders() -> Vec<Place> {
    imp::cloud_folders()
}

/// 설치된 리눅스 배포판(WSL)의 파일 시스템 — 기본 배포판이 맨 앞. Windows 가 아니면 없다.
pub fn linux_roots() -> Vec<Place> {
    imp::linux_roots()
}

/// 볼륨을 한 번 꺼내 본다(블로킹). `root` 는 볼륨 맨 위(`E:\`, `/Volumes/SD_CARD`).
pub fn eject(root: &Path) -> Result<(), EjectError> {
    imp::eject(root)
}

#[cfg(target_os = "windows")]
#[path = "windows/mod.rs"]
mod imp;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod imp;
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
#[path = "other.rs"]
mod imp;
