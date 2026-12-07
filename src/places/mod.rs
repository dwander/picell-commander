//! 자리 — 사이드바가 보여 주는 곳들: 즐겨찾기 폴더, 드라이브, 클라우드 폴더, 리눅스 배포판. 앱 전역 하나([`Places`])를 모든
//! 창의 사이드바가 읽는다.
//!
//! | 파일 | 맡은 일 |
//! |---|---|
//! | [`favorites`] | 홈과 사용자 폴더 |
//! | [`volume`] | 드라이브 하나의 종류·이름·용량, 크기 적기 (순수) |
//! | [`place`] | 드라이브가 아닌 항목 하나 (순수) |
//! | [`eject`] | 꺼내기 — 한 번, 막혔으면 다시 |
//!
//! OS 에 묻는 일(드라이브·클라우드·배포판 목록, 꺼내기)은 [`crate::platform::volumes`] 가 한다.
//!
//! ## 언제 읽나
//! 목록은 백그라운드에서 [`POLL_INTERVAL`] 마다 다시 읽고(USB·SD 를 꽂고 뺀 것, 클라우드 앱을 깔고 지운 것), 바뀌었을 때만 전역을
//! 쓴다 — 사이드바는 그때만 다시 그려진다. 즐겨찾기는 OS 에 바로 물을 수 있어 시작할 때 채워 첫 화면부터 보인다.
//!
//! ## 클라우드
//! 지금 **등록된** 동기화 루트만 본다(Windows Cloud Files API, macOS File Provider). 서비스마다 알려진 폴더(`~/Dropbox`,
//! `~/iCloudDrive`)가 있는지로 찾으면, 앱을 지워도 사용자 파일이 든 그 폴더는 남아 지운 서비스가 계속 보인다(rustyfiles 의 문제).

mod eject;
mod favorites;
mod place;
mod volume;

pub use eject::{EjectError, retry as retry_eject, try_once as try_eject};
pub use place::{Place, PlaceKind};
pub use volume::{Space, Volume, VolumeKind, format_size};

use crate::platform;
use gpui::{App, Global};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// 목록을 다시 읽는 간격 — USB·SD 를 꽂고 뺀 것이 이만큼 안에 보인다.
const POLL_INTERVAL: Duration = Duration::from_secs(2);

/// 한 번 읽은 목록.
#[derive(Clone, Debug, Default, PartialEq)]
struct Snapshot {
    favorites: Vec<Place>,
    volumes: Vec<Volume>,
    clouds: Vec<Place>,
    linux: Vec<Place>,
}

/// 목록 전부를 OS 에 묻는다(블로킹 — 백그라운드에서). 클라우드 앱이 드라이브 문자로 붙인 볼륨은 드라이브가 아니라 클라우드
/// 묶음에 둔다 — 곁의 클라우드 폴더(OneDrive …)와 같은 것이다.
fn scan() -> Snapshot {
    let (cloud_volumes, volumes): (Vec<_>, Vec<_>) =
        platform::volumes::volumes().into_iter().partition(|volume| volume.kind == VolumeKind::Cloud);
    let mut clouds = platform::volumes::cloud_folders();
    clouds.extend(cloud_volumes.into_iter().map(|volume| Place::new(volume.name, volume.root, PlaceKind::Cloud)));
    Snapshot { favorites: favorites::favorites(), volumes, clouds, linux: platform::volumes::linux_roots() }
}

/// 사이드바가 보여 주는 자리들 — 앱 전역.
#[derive(Default)]
pub struct Places {
    snapshot: Snapshot,
    /// 꺼내는 중인 볼륨 — 그 행의 꺼내기 단추 자리가 스피너가 된다(눌렸는지 모르고 다시 누르지 않게).
    ejecting: BTreeSet<PathBuf>,
}

impl Global for Places {}

impl Places {
    pub fn favorites(&self) -> &[Place] {
        &self.snapshot.favorites
    }

    pub fn volumes(&self) -> &[Volume] {
        &self.snapshot.volumes
    }

    pub fn clouds(&self) -> &[Place] {
        &self.snapshot.clouds
    }

    pub fn linux(&self) -> &[Place] {
        &self.snapshot.linux
    }

    pub fn is_ejecting(&self, root: &Path) -> bool {
        self.ejecting.contains(root)
    }
}

/// 즐겨찾기를 채우고 목록 읽기를 시작한다 — 앱 시작에 한 번, 첫 창 전에.
pub fn init(cx: &mut App) {
    cx.set_global(Places { snapshot: Snapshot { favorites: favorites::favorites(), ..Snapshot::default() }, ..Places::default() });
    cx.spawn(async |cx| {
        loop {
            refresh_now(cx).await;
            cx.background_executor().timer(POLL_INTERVAL).await;
        }
    })
    .detach();
}

/// 다음 읽기를 기다리지 않고 지금 다시 읽는다 — 꺼낸 드라이브를 바로 목록에서 뺀다.
pub fn refresh(cx: &mut App) {
    cx.spawn(async |cx| refresh_now(cx).await).detach();
}

async fn refresh_now(cx: &mut gpui::AsyncApp) {
    let snapshot = cx.background_executor().spawn(async { scan() }).await;
    cx.update(|cx| {
        // 같은지는 읽기로 먼저 본다 — 바뀌지 않아도 `global_mut` 는 "바뀜" 이라 사이드바가 다시 그려진다.
        if cx.global::<Places>().snapshot != snapshot {
            cx.global_mut::<Places>().snapshot = snapshot;
        }
    });
}

/// 꺼내기를 시작한다고 적는다 — 이미 꺼내는 중이면 `false`(아무것도 하지 않는다).
pub fn begin_eject(root: &Path, cx: &mut App) -> bool {
    if cx.global::<Places>().is_ejecting(root) {
        return false;
    }
    cx.global_mut::<Places>().ejecting.insert(root.to_path_buf());
    true
}

/// 꺼내기가 끝났다(성공·실패 모두) — 실패면 행이 그대로 남으니 스피너를 단추로 되돌린다.
pub fn end_eject(root: &Path, cx: &mut App) {
    cx.global_mut::<Places>().ejecting.remove(root);
}

/// 두 위치가 같은 자리인가 — 끝의 경로 구분자와 (ASCII) 대소문자는 가리지 않는다. Windows 와 macOS 기본 볼륨은 대소문자를
/// 가리지 않는 파일 시스템이다.
pub fn same_location(a: &str, b: &str) -> bool {
    const SEPARATORS: [char; 2] = ['\\', '/'];
    a.trim_end_matches(SEPARATORS).eq_ignore_ascii_case(b.trim_end_matches(SEPARATORS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locations_match_regardless_of_case_and_trailing_separator() {
        assert!(same_location(r"C:\", r"c:"));
        assert!(same_location(r"C:\Users\Me\Downloads", r"c:\users\me\downloads\"));
        assert!(same_location("/", "/"));
        assert!(!same_location(r"C:\Users\Me", r"C:\Users\Me\Documents"));
    }
}
