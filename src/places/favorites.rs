//! 즐겨찾기 — 홈과 사용자 폴더(바탕 화면·다운로드·문서·사진·음악·동영상). OS 가 아는 실제 자리를 쓴다(`dirs` — Windows 는
//! 알려진 폴더 API 라 사용자가 옮긴 폴더·OneDrive 로 백업되는 폴더도 따라간다). 지금 있는 폴더만 올린다.
//!
//! 이름은 그 OS 가 부르는 대로 — 사용자가 탐색기·Finder 에서 보던 이름과 같아야 한다. 바탕 화면만 갈린다(macOS 는 데스크탑).

use super::{Place, PlaceKind};
use std::path::PathBuf;

/// 바탕 화면 폴더 이름 — 탐색기 "바탕 화면", Finder "데스크탑"(picell-gpui 맥 실측).
const DESKTOP_NAME: &str = cfg_select! { target_os = "macos" => "데스크탑", _ => "바탕 화면" };

/// 사이드바 즐겨찾기 차례.
pub fn favorites() -> Vec<Place> {
    let candidates: [(PlaceKind, &str, Option<PathBuf>); 7] = [
        (PlaceKind::Home, "홈", dirs::home_dir()),
        (PlaceKind::Desktop, DESKTOP_NAME, dirs::desktop_dir()),
        (PlaceKind::Downloads, "다운로드", dirs::download_dir()),
        (PlaceKind::Documents, "문서", dirs::document_dir()),
        (PlaceKind::Pictures, "사진", dirs::picture_dir()),
        (PlaceKind::Music, "음악", dirs::audio_dir()),
        (PlaceKind::Videos, "동영상", dirs::video_dir()),
    ];
    candidates
        .into_iter()
        .filter_map(|(kind, name, path)| path.filter(|path| path.is_dir()).map(|path| Place::new(name, path, kind)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_comes_first_and_every_favorite_exists() {
        let favorites = favorites();
        assert_eq!(favorites.first().map(|place| place.kind), Some(PlaceKind::Home));
        assert!(favorites.iter().all(|place| place.path.is_dir()));
    }
}
