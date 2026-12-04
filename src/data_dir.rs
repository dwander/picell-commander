//! 앱 데이터 폴더 — 다음 실행까지 남길 것(창 배치)을 두는 자리.

use std::path::PathBuf;

/// 데이터 폴더를 묶는 벤더 폴더 — Windows 는 `%APPDATA%\<벤더>\<앱>` 이 관례다. macOS 는 `~/Library/Application Support` 아래에
/// 앱 폴더를 바로 둔다(Finder 에서 앱 이름으로 찾을 수 있어야 한다). Cargo.toml `authors` 를 가져다 쓰지 않는다 — 여럿이면
/// `:` 로 잇고 메일 주소가 붙어 Windows 경로가 깨진다.
const VENDOR_DIR: Option<&str> = cfg_select! { target_os = "macos" => None, _ => Some("4toWorks") };

/// Windows `%APPDATA%\4toWorks\PiCell Commander`, macOS `~/Library/Application Support/PiCell Commander`.
/// 자동화 인스턴스는 격리 폴더 — 시험이 사용자의 창 배치를 바꾸지 않는다.
pub fn data_dir() -> PathBuf {
    if let Some(dir) = crate::dev_automation::isolated_data_dir() {
        return dir;
    }
    let mut dir = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
    dir.extend(VENDOR_DIR);
    dir.join(crate::app::APP_NAME)
}
