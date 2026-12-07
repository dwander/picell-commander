//! WSL 배포판 — 사이드바 "리눅스" 묶음. picell-gpui `services/wsl.rs` 를 옮겼다.
//!
//! 목록은 레지스트리(`HKCU\…\Lxss`)에서만 만든다. 배포판 폴더(`\\wsl.localhost\Ubuntu`)는 건드리는 순간 멈춰 있던 배포판을
//! 부팅시키고(수 초), `wsl.exe -l` 은 프로세스를 띄운다 — 이 목록은 주기적으로 읽힌다.

use super::{from_wide, wide};
use crate::places::{Place, PlaceKind};
use std::ffi::c_void;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, RRF_RT_REG_DWORD, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW,
    RegGetValueW, RegOpenKeyExW,
};
use windows::core::{PCWSTR, PWSTR};

/// 배포판 등록 키 — 하위 키(GUID)마다 배포판 하나, 기본 배포판의 GUID 는 `DefaultDistribution` 값.
const LXSS_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Lxss";
/// 설치를 마친 배포판의 `State` — 설치·변환·제거 중이면 다른 값이라 아직(이제) 열 수 없다.
const STATE_INSTALLED: u32 = 1;
/// 배포판 파일 시스템의 UNC 호스트 — Windows 11 은 탐색기가 쓰는 `wsl.localhost`, 그 전 빌드는 `wsl$` 만 안다.
const UNC_HOST: &str = "wsl.localhost";
const UNC_HOST_LEGACY: &str = "wsl$";
/// Windows 11 의 첫 빌드 번호.
const WINDOWS_11_BUILD: u32 = 22000;
const CURRENT_VERSION_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
/// 레지스트리 키 이름 최대 길이(UTF-16) + NUL.
const KEY_NAME_LEN: usize = 256;

/// 레지스트리에서 읽은 배포판 하나.
struct Distro {
    name: String,
    is_default: bool,
}

/// 설치된 배포판 — 기본 배포판이 맨 앞, 나머지는 이름 차례. WSL 이 없으면 빈 목록.
pub fn distros() -> Vec<Place> {
    let Some(guids) = subkeys(HKEY_CURRENT_USER, LXSS_KEY) else {
        return Vec::new();
    };
    let default = string_value(HKEY_CURRENT_USER, LXSS_KEY, "DefaultDistribution");
    let distros = guids
        .into_iter()
        .filter_map(|guid| {
            let key = format!(r"{LXSS_KEY}\{guid}");
            if dword_value(HKEY_CURRENT_USER, &key, "State").is_some_and(|state| state != STATE_INSTALLED) {
                return None;
            }
            let name = string_value(HKEY_CURRENT_USER, &key, "DistributionName")?;
            let is_default = default.as_deref().is_some_and(|default| default.eq_ignore_ascii_case(&guid));
            Some(Distro { name, is_default })
        })
        .collect();
    // 빌드를 못 읽으면 어느 빌드에서나 열리는 옛 표기.
    let host = if windows_build().is_some_and(|build| build >= WINDOWS_11_BUILD) { UNC_HOST } else { UNC_HOST_LEGACY };
    places_of(distros, host)
}

/// 배포판들을 사이드바 항목으로 — 기본 배포판이 맨 앞(클라우드의 OneDrive 처럼), 나머지는 이름 차례.
fn places_of(mut distros: Vec<Distro>, host: &str) -> Vec<Place> {
    distros.sort_by(|a, b| b.is_default.cmp(&a.is_default).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    distros
        .into_iter()
        .map(|distro| {
            let path = format!(r"\\{host}\{}", distro.name);
            Place::new(distro.name, path, PlaceKind::Linux)
        })
        .collect()
}

/// Windows 빌드 번호(`CurrentBuildNumber`).
fn windows_build() -> Option<u32> {
    string_value(HKEY_LOCAL_MACHINE, CURRENT_VERSION_KEY, "CurrentBuildNumber")?.trim().parse().ok()
}

/// 문자열 값 — 없거나 비었으면 `None`.
fn string_value(root: HKEY, key: &str, name: &str) -> Option<String> {
    let (key, name) = (wide(key), wide(name));
    let mut bytes = 0u32;
    // SAFETY: NUL 로 끝나는 키·값 이름. 첫 호출은 크기만 묻는다.
    let sized = unsafe {
        RegGetValueW(root, PCWSTR(key.as_ptr()), PCWSTR(name.as_ptr()), RRF_RT_REG_SZ, None, None, Some(&mut bytes))
    };
    if sized != ERROR_SUCCESS || bytes == 0 {
        return None;
    }
    let mut buffer = vec![0u16; (bytes as usize).div_ceil(size_of::<u16>())];
    // SAFETY: 위에서 물은 크기만큼의 버퍼.
    let read = unsafe {
        RegGetValueW(
            root,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast::<c_void>()),
            Some(&mut bytes),
        )
    };
    let value = from_wide(&buffer);
    (read == ERROR_SUCCESS && !value.is_empty()).then_some(value)
}

/// DWORD 값.
fn dword_value(root: HKEY, key: &str, name: &str) -> Option<u32> {
    let (key, name) = (wide(key), wide(name));
    let mut value = 0u32;
    let mut bytes = size_of::<u32>() as u32;
    // SAFETY: NUL 로 끝나는 키·값 이름과 u32 출력 칸.
    let read = unsafe {
        RegGetValueW(
            root,
            PCWSTR(key.as_ptr()),
            PCWSTR(name.as_ptr()),
            RRF_RT_REG_DWORD,
            None,
            Some(std::ptr::from_mut(&mut value).cast::<c_void>()),
            Some(&mut bytes),
        )
    };
    (read == ERROR_SUCCESS).then_some(value)
}

/// 키의 하위 키 이름들 — 키가 없으면 `None`.
fn subkeys(root: HKEY, key: &str) -> Option<Vec<String>> {
    let key = wide(key);
    let mut handle = HKEY::default();
    // SAFETY: NUL 로 끝나는 키 이름과 출력 칸. 연 키는 아래에서 닫는다.
    if unsafe { RegOpenKeyExW(root, PCWSTR(key.as_ptr()), None, KEY_READ, &mut handle) } != ERROR_SUCCESS {
        return None;
    }
    let mut names = Vec::new();
    for index in 0.. {
        let mut name = [0u16; KEY_NAME_LEN];
        let mut len = name.len() as u32;
        // SAFETY: 길이를 아는 이름 버퍼.
        let result =
            unsafe { RegEnumKeyExW(handle, index, Some(PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None) };
        if result != ERROR_SUCCESS {
            break;
        }
        names.push(from_wide(&name));
    }
    // SAFETY: 위에서 연 키를 한 번 닫는다.
    let _ = unsafe { RegCloseKey(handle) };
    Some(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_distro_comes_first_then_by_name() {
        let distro = |name: &str, is_default| Distro { name: name.into(), is_default };
        let places = places_of(vec![distro("Ubuntu", false), distro("Debian", false), distro("Arch", true)], UNC_HOST);
        let names: Vec<_> = places.iter().map(|place| place.name.as_str()).collect();
        assert_eq!(names, ["Arch", "Debian", "Ubuntu"]);
        assert_eq!(places[0].path, std::path::Path::new(r"\\wsl.localhost\Arch"));
    }

    #[test]
    fn windows_build_is_readable() {
        assert!(windows_build().is_some_and(|build| build > 0));
    }
}
