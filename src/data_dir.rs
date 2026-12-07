//! 앱 데이터 폴더 — 다음 실행까지 남길 것(창 배치·칸 너비)을 두는 자리, 그리고 거기 JSON 파일을 읽고 쓰는 길.

use serde::Serialize;
use serde::de::DeserializeOwned;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

/// 데이터 폴더를 묶는 벤더 폴더 — Windows 는 `%APPDATA%\<벤더>\<앱>` 이 관례다. macOS 는 `~/Library/Application Support` 아래에
/// 앱 폴더를 바로 둔다(Finder 에서 앱 이름으로 찾을 수 있어야 한다). Cargo.toml `authors` 를 가져다 쓰지 않는다 — 여럿이면
/// `:` 로 잇고 메일 주소가 붙어 Windows 경로가 깨진다.
const VENDOR_DIR: Option<&str> = cfg_select! { target_os = "macos" => None, _ => Some("4toWorks") };

/// 임시 파일 번호 — 앱이 여럿 떠 있거나 쓰기가 겹쳐도 남이 반쯤 쓴 파일을 바꿔 끼우지 않게 쓰기마다 이름이 다르다.
static NEXT_TEMP: AtomicU32 = AtomicU32::new(0);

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

/// 데이터 폴더의 JSON 파일을 읽는다. 없거나 읽을 수 없으면 `None` — 부르는 쪽은 기본값으로 시작하고 다음 저장이 덮어쓴다
/// (파일은 바깥 입력이다).
pub fn read_json<T: DeserializeOwned>(file_name: &str) -> Option<T> {
    let bytes = std::fs::read(data_dir().join(file_name)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

/// 데이터 폴더의 JSON 파일에 쓴다 — 임시 파일에 쓰고 바꿔 끼운다(쓰다 끝나도 앞의 내용이 남는다). 블로킹이라 백그라운드에서.
pub fn write_json<T: Serialize>(file_name: &str, value: &T) -> io::Result<()> {
    let path = data_dir().join(file_name);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let number = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let temp = path.with_extension(format!("json.{}-{number}.tmp", std::process::id()));
    let written = std::fs::write(&temp, serde_json::to_vec_pretty(value)?).and_then(|()| std::fs::rename(&temp, &path));
    if written.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    written
}
