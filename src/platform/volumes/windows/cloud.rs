//! 클라우드 폴더 — Cloud Files API 에 **지금 등록된** 동기화 루트. picell-gpui `services/folder.rs` 의 `sync_root_drives` 를
//! 옮겼다.
//!
//! macOS 의 File Provider 에 해당하는 공통 규칙이다. OneDrive·iCloud Drive·iCloud 사진·Dropbox·휴대폰 연결이 모두 여기 등록하고
//! (picell-gpui 실측), 탐색기 왼쪽 탐색 창의 클라우드 항목도 이 등록에서 나오므로 표시 이름도 탐색기와 같다("OneDrive -
//! Personal"). 사용자가 폴더 위치를 옮겨도 등록된 경로를 그대로 받으므로 따라간다.
//!
//! 앱을 지우면 등록이 빠진다 — 서비스마다 알려진 폴더(`~/Dropbox`·`~/iCloudDrive`)가 있는지로 찾으면 지운 앱의 폴더가 남아
//! 계속 보인다(rustyfiles). 등록이 남았는데 폴더가 없는 경우도 있어 실재하는 폴더만 올린다.

use crate::places::{Place, PlaceKind, same_location};
use std::path::PathBuf;
use std::sync::Once;
use windows::Storage::Provider::StorageProviderSyncRootManager;
use windows::Win32::UI::Shell::SHLoadIndirectString;
use windows::core::HSTRING;

/// OneDrive 가 등록하는 ID 의 머리(`OneDrive!<SID>!Personal|…`, 회사 계정은 `!Business1|…`).
const ONEDRIVE_ID_PREFIX: &str = "OneDrive!";
/// 표시 이름을 받을 버퍼 길이(UTF-16) — MAX_PATH 면 충분하다.
const NAME_BUF_LEN: usize = 260;

/// 등록된 동기화 루트 — OneDrive 가 맨 앞(OS 기본 클라우드 — macOS 가 iCloud Drive 를 앞에 두는 것과 같은 규칙), 나머지는
/// 이름 차례. 한 폴더를 두 번 등록한 앱(구분자 붙은 경로와 안 붙은 경로 — rustyfiles 의 Nextcloud)은 한 번만.
pub fn sync_roots() -> Vec<Place> {
    let roots = match StorageProviderSyncRootManager::GetCurrentSyncRoots() {
        Ok(roots) => roots,
        Err(error) => {
            // 목록은 주기적으로 읽는다 — 같은 실패를 매번 찍지 않는다.
            static REPORTED: Once = Once::new();
            REPORTED.call_once(|| eprintln!("[places] 클라우드 동기화 루트를 읽지 못했다: {error}"));
            return Vec::new();
        }
    };
    let mut items: Vec<(bool, Place)> = roots
        .into_iter()
        .filter_map(|info| {
            let path = PathBuf::from(info.Path().ok()?.Path().ok()?.to_os_string());
            if !path.is_dir() {
                return None;
            }
            let name = info
                .DisplayNameResource()
                .ok()
                .map(|resource| resolve_indirect(&resource))
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| path.file_name().unwrap_or_default().to_string_lossy().into_owned());
            let is_onedrive = info.Id().is_ok_and(|id| id.to_string().starts_with(ONEDRIVE_ID_PREFIX));
            Some((is_onedrive, Place::new(name, path, PlaceKind::Cloud)))
        })
        .collect();
    items.sort_by(|(a_onedrive, a), (b_onedrive, b)| {
        b_onedrive.cmp(a_onedrive).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    let mut places: Vec<Place> = Vec::with_capacity(items.len());
    for (_, place) in items {
        if !places.iter().any(|known| same_location(&known.path.to_string_lossy(), &place.path.to_string_lossy())) {
            places.push(place);
        }
    }
    places
}

/// 표시 이름 리소스를 사람이 읽는 문자열로. 대개 평문이지만 `@<모듈>,-<ID>` 꼴의 간접 문자열도 허용되는 자리라 그때만 셸에
/// 풀어 달라고 한다(실패하면 빈 문자열 → 폴더 이름).
fn resolve_indirect(resource: &HSTRING) -> String {
    let text = resource.to_string();
    if !text.starts_with('@') {
        return text;
    }
    let mut buffer = [0u16; NAME_BUF_LEN];
    // SAFETY: NUL 로 끝나는 HSTRING 과 길이를 아는 출력 버퍼.
    if unsafe { SHLoadIndirectString(resource, &mut buffer, None) }.is_err() {
        return String::new();
    }
    super::from_wide(&buffer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_root_exists_and_is_named() {
        // 무엇이 나오는지는 기계마다 다르다 — 나온 것은 실재하고 이름이 있다.
        for place in sync_roots() {
            assert!(place.path.is_dir() && !place.name.is_empty(), "{place:?}");
        }
    }
}
