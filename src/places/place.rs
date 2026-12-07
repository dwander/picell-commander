//! 자리 하나 — 드라이브가 아닌 사이드바 항목(즐겨찾기 폴더·클라우드 폴더·리눅스 배포판). 순수 값(규칙 7).

use std::path::PathBuf;

/// 무엇을 가리키는 자리인가 — 사이드바가 아이콘을 고른다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceKind {
    Home,
    Desktop,
    Downloads,
    Documents,
    Pictures,
    Music,
    Videos,
    /// 클라우드 동기화 폴더(OneDrive·iCloud Drive·Dropbox …)와 클라우드 앱이 붙인 드라이브. 서비스마다 아이콘을 두지 않는다.
    Cloud,
    /// 리눅스 배포판의 파일 시스템(WSL `\\wsl.localhost\Ubuntu`).
    #[cfg_attr(not(target_os = "windows"), expect(dead_code, reason = "WSL 은 Windows 에만 있다"))]
    Linux,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub name: String,
    pub path: PathBuf,
    pub kind: PlaceKind,
}

impl Place {
    pub fn new(name: impl Into<String>, path: impl Into<PathBuf>, kind: PlaceKind) -> Self {
        Self { name: name.into(), path: path.into(), kind }
    }
}
