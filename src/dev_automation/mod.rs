//! 개발용 자동화 채널 — 테스트 조작이 **사용자의 진짜 커서·키보드·포커스와 섞이지 않게** 한다.
//! (`../picell-gpui/src/dev_automation` 에서 가져왔다.)
//!
//! 디버그 빌드를 `COMMANDER_AUTOMATION=1` 로 띄우면 127.0.0.1 임시 포트를 열고, 한 줄 명령(`click 640 400`,
//! `drag …`, `key escape`, `shot a.png` …)을 받아 GPUI 에 **직접** 이벤트를 넣는다(`Window::dispatch_event`).
//! 앱 창이 다른 창 뒤에 가려져 있어도 되고, 조작 지점은 창 위에 가상 커서로 그려 보인다.
//! 띄우기·명령 보내기는 `scripts/launch.ps1`·`ctl.ps1`(맥 `.sh`) — 사용법은 `/run-app` 스킬.
//!
//! - [`protocol`] 명령 문법 · [`server`] 포트·인증 · [`driver`] 이벤트 주입 · [`cursor`] 가상 커서 ·
//!   [`capture`] 가려진 창 캡처 · [`focus_guard`] 명령이 연 창의 포커스 가로채기 차단 (뒤 둘은 OS 경계)
//! - **릴리스 빌드에는 구현이 아예 들어가지 않는다** — 원격 조작 통로를 배포본에 남기지 않는다.
//! - GPUI 밖에서 처리되는 OS 동작(타이틀바 빈 곳 끌기로 창 이동·창 가장자리 크기 조절·캡션 단추, 진짜 마우스 캡처)은
//!   흉내 낼 수 없다 — 그건 `scripts/drive.ps1`(창 메시지) 나 사용자 손으로 확인한다.

#[cfg(debug_assertions)]
mod capture;
#[cfg(debug_assertions)]
mod cursor;
#[cfg(debug_assertions)]
mod driver;
#[cfg(debug_assertions)]
mod focus_guard;
#[cfg(debug_assertions)]
mod protocol;
#[cfg(debug_assertions)]
mod server;

use gpui::App;

/// 켜는 스위치. 비었거나 `0` 이면 끈 것으로 본다.
const ENV_VAR: &str = "COMMANDER_AUTOMATION";
/// 접속 정보 파일(`automation.json`)·앱 출력을 둘 격리 폴더 — 띄우는 스크립트가 넘긴다.
#[cfg(debug_assertions)]
const DATA_DIR_VAR: &str = "COMMANDER_TEST_DATA_DIR";

/// 자동화 모드로 떴는가 — 디버그 빌드 + 환경변수. 릴리스는 항상 `false`.
pub fn enabled() -> bool {
    cfg!(debug_assertions) && std::env::var_os(ENV_VAR).is_some_and(|v| !v.is_empty() && v != "0")
}

/// 앱 초기화 중 **창을 만들기 전에** 호출 (가상 커서가 창 루트 플러그인이라 이후 창에만 붙는다).
/// 자동화 모드가 아니면 아무것도 하지 않는다.
pub fn init(cx: &mut App) {
    #[cfg(debug_assertions)]
    if enabled() {
        cursor::install(cx);
        focus_guard::install();
        if let Err(e) = server::start(cx) {
            eprintln!("[자동화] 서버 시작 실패: {e}");
        }
    }
    #[cfg(not(debug_assertions))]
    let _ = cx;
}

/// 자동화 모드면 앱 데이터를 둘 격리 폴더 — 시험이 사용자의 데이터를 읽거나 바꾸지 않게.
pub fn isolated_data_dir() -> Option<std::path::PathBuf> {
    cfg_select! {
        debug_assertions => enabled().then(data_dir),
        _ => None,
    }
}

/// 격리 폴더 — 스크립트가 안 넘겼으면 임시 폴더 아래.
#[cfg(debug_assertions)]
fn data_dir() -> std::path::PathBuf {
    std::env::var_os(DATA_DIR_VAR)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("picell-commander-automation"))
}
