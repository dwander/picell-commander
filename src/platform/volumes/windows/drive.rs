//! 드라이브 문자 하나의 종류·이름·용량 — picell-gpui `services/folder.rs` 의 `win_drive` 를 옮겼다.
//!
//! `GetDriveTypeW` 로 네트워크·광학을 바로 가르고, 고정·이동식은 장치의 버스 종류로 USB·SD·내장을 가른다([`super::device`]).
//! 고정으로 보여도 네트워크 연결(WNet 공급자)이 걸린 드라이브는 네트워크다.

use super::{device, from_wide, wide};
use crate::places::{Space, Volume, VolumeKind};
use std::path::Path;
use windows::Win32::Foundation::{ERROR_CONNECTION_UNAVAIL, ERROR_MORE_DATA, NO_ERROR, WIN32_ERROR};
use windows::Win32::NetworkManagement::WNet::WNetGetConnectionW;
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
use windows::core::{PCWSTR, PWSTR};

// `GetDriveTypeW` 반환값.
const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;
const DRIVE_REMOTE: u32 = 4;
const DRIVE_CDROM: u32 = 5;
/// 드라이브 문자 수(A‥Z) — `GetLogicalDrives` 비트 수.
const LETTERS: u8 = 26;
/// Win32 경로 버퍼 길이(`MAX_PATH`) — 볼륨 라벨·원격 이름.
pub const MAX_PATH: usize = 260;
/// Google Drive 가 붙인 드라이브의 볼륨 이름 — 한국어 Windows 에서도 이대로다(실측).
const GOOGLE_DRIVE_LABEL: &str = "Google Drive";

/// 지금 있는 드라이브 — 문자 차례.
pub fn volumes() -> Vec<Volume> {
    // SAFETY: 인자 없는 조회.
    let present = unsafe { GetLogicalDrives() };
    (0..LETTERS).filter(|i| present & (1 << i) != 0).filter_map(|i| volume(b'A' + i)).collect()
}

fn volume(letter: u8) -> Option<Volume> {
    let letter = letter as char;
    let root = format!(r"{letter}:\");
    let root_w = wide(&root);
    // SAFETY: NUL 로 끝나는 경로.
    let drive_type = unsafe { GetDriveTypeW(PCWSTR(root_w.as_ptr())) };
    if drive_type == DRIVE_REMOTE {
        // ⚠ 서버에 묻지 않는다 — 응답 없는 서버는 `exists` 한 번에 21초를 막는다(picell-gpui 실측). 그래서 끊긴 드라이브도
        // 탐색기처럼 남고, 이름은 볼륨 라벨 대신 연결 표의 공유 이름이다.
        let name = share_name(&root).unwrap_or_else(|| VolumeKind::Network.label().to_string());
        return Some(Volume { name: with_letter(&name, letter), root: root.into(), kind: VolumeKind::Network, space: None });
    }
    // 매체 없는 카드 리더·빈 광학 드라이브는 문자만 있고 열리지 않는다 — 목록에 올리지 않는다.
    if !Path::new(&root).exists() {
        return None;
    }
    let label = volume_label(&root_w);
    let kind = match classify(&root, drive_type) {
        VolumeKind::Internal | VolumeKind::Unknown if is_google_drive(label.as_deref(), &root) => VolumeKind::Cloud,
        kind => kind,
    };
    let name = match (label, kind) {
        // 클라우드 볼륨은 드라이브 문자 없이 서비스 이름만 — 곁의 클라우드 폴더(OneDrive …)와 같은 모양이어야 한다.
        (Some(label), VolumeKind::Cloud) => label,
        (Some(label), _) => with_letter(&label, letter),
        (None, _) => with_letter(kind.label(), letter),
    };
    // 네트워크·클라우드는 용량을 묻지 않는다 — 공급자 서비스를 거친다.
    let space = if matches!(kind, VolumeKind::Network | VolumeKind::Cloud) { None } else { space(&root_w) };
    Some(Volume { name, root: root.into(), kind, space })
}

/// Google Drive(데스크톱용)가 붙인 드라이브인가. Google Drive 는 Cloud Files API 에 등록하지 않고 자기 파일 시스템 드라이버로
/// 드라이브 문자(기본 `G:`)를 붙인다 — 장치 설명(제조사)이 없어 MYBOX 처럼 제조사로 가를 수 없고, 레지스트리에도 붙인 문자가
/// 없다(실측). 그래서 볼륨 이름과 "저장 장치 설명이 없는 가상 볼륨" 을 함께 본다 — 같은 이름을 붙인 USB 는 장치 설명이 있어
/// 걸리지 않는다. 앱을 끄거나 지우면 드라이브째 사라지므로 지운 앱이 남는 일도 없다.
fn is_google_drive(label: Option<&str>, root: &str) -> bool {
    label == Some(GOOGLE_DRIVE_LABEL) && device::is_virtual(root)
}

fn classify(root: &str, drive_type: u32) -> VolumeKind {
    match drive_type {
        DRIVE_CDROM => VolumeKind::Optical,
        // 마이박스 같은 WNet 공급자 방식의 클라우드 드라이브는 고정 드라이브로 보이지만 네트워크 연결이 걸려 있다.
        DRIVE_FIXED | DRIVE_REMOVABLE if is_network_connection(root) => VolumeKind::Network,
        // 버스를 못 읽으면 "드라이브"(꺼내기 단추 없음 — 내장과 같은 취급).
        DRIVE_FIXED | DRIVE_REMOVABLE => device::bus_kind(root).unwrap_or(VolumeKind::Unknown),
        _ => VolumeKind::Unknown,
    }
}

/// 탐색기와 같은 `이름 (E:)`.
fn with_letter(name: &str, letter: char) -> String {
    format!("{name} ({letter}:)")
}

/// 볼륨 라벨 = 사용자가 지정한 드라이브 이름. 비었거나 못 읽으면 `None`.
fn volume_label(root_w: &[u16]) -> Option<String> {
    let mut name = [0u16; MAX_PATH + 1];
    // SAFETY: NUL 로 끝나는 경로와 길이를 아는 버퍼.
    unsafe { GetVolumeInformationW(PCWSTR(root_w.as_ptr()), Some(&mut name[..]), None, None, None, None) }.ok()?;
    let label = from_wide(&name);
    let label = label.trim();
    (!label.is_empty()).then(|| label.to_string())
}

fn space(root_w: &[u16]) -> Option<Space> {
    let (mut free, mut total) = (0u64, 0u64);
    // SAFETY: NUL 로 끝나는 경로와 출력 칸 둘.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(root_w.as_ptr()), Some(&mut free), Some(&mut total), None) }.ok()?;
    (total > 0).then_some(Space { total, free })
}

/// 드라이브(`E:\`)에 걸린 네트워크 연결 — (결과, 원격 이름). 연결 표만 읽어 서버를 건드리지 않는다.
fn connection(root: &str) -> (WIN32_ERROR, String) {
    let local = wide(&root[..2]);
    let mut remote = [0u16; MAX_PATH];
    let mut len = remote.len() as u32;
    // SAFETY: NUL 로 끝나는 장치 이름(`E:`)과 길이를 함께 넘기는 버퍼.
    let result = unsafe { WNetGetConnectionW(PCWSTR(local.as_ptr()), Some(PWSTR(remote.as_mut_ptr())), &mut len) };
    (result, from_wide(&remote))
}

/// 네트워크 연결(매핑·WNet 공급자)이 걸려 있나. 버퍼가 모자라도(`ERROR_MORE_DATA`) 연결은 있다.
fn is_network_connection(root: &str) -> bool {
    matches!(connection(root).0, NO_ERROR | ERROR_MORE_DATA)
}

/// 매핑된 드라이브의 공유 이름 — 끊긴 드라이브도 기억된 이름을 준다.
fn share_name(root: &str) -> Option<String> {
    let (result, remote) = connection(root);
    matches!(result, NO_ERROR | ERROR_CONNECTION_UNAVAIL).then(|| share_tail(&remote).map(str::to_string)).flatten()
}

/// 원격 이름의 맨 끝 조각 — `\\nas\photo` → `photo`. WebDAV 는 `https://nas/dav` 꼴로도 온다.
fn share_tail(remote: &str) -> Option<&str> {
    const SEPARATORS: [char; 2] = ['\\', '/'];
    remote.trim_end_matches(SEPARATORS).rsplit(SEPARATORS).next().filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_tail_is_the_last_piece() {
        assert_eq!(share_tail(r"\\nas\photo"), Some("photo"));
        assert_eq!(share_tail(r"\\nas\photo\"), Some("photo"));
        assert_eq!(share_tail("https://nas/dav"), Some("dav"));
        assert_eq!(share_tail(""), None);
    }

    #[test]
    fn system_drive_is_listed_with_its_letter_and_space() {
        let system = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        let volume = volumes().into_iter().find(|v| v.root.to_string_lossy().starts_with(&system)).expect("시스템 드라이브");
        assert!(volume.name.ends_with(&format!("({system})")), "{}", volume.name);
        assert!(volume.space.is_some());
        assert!(!volume.kind.is_ejectable());
    }
}
