//! 창 명령과 단축키 — 전체화면·새 창·종료. 처리기는 창 루트([`super::CommanderWindow`])에, 종료만 앱 전역에 있다.

use super::APP_NAME;
use gpui::{App, KeyBinding, Menu, MenuItem, actions};

actions!(commander, [ToggleFullscreen, NewWindow, Quit]);

/// 전체화면 — macOS 는 F11 이 시스템 예약(데스크탑 보기)이라 표준 "전체 화면 시작" 키를 쓴다(규칙 12).
const FULLSCREEN_KEY: &str = cfg_select! { target_os = "macos" => "ctrl-cmd-f", _ => "f11" };
/// 새 창 — Ctrl+N / ⌘N. (`secondary-` 별칭은 `KeyBinding::new` 가 받지 않는다 — 키맵 파일 읽기 전용이다.)
const NEW_WINDOW_KEY: &str = cfg_select! { target_os = "macos" => "cmd-n", _ => "ctrl-n" };
/// 종료 — macOS 만 앱 종료 키가 관례다. 다른 OS 는 창을 닫으면 끝난다.
const QUIT_KEY: Option<&str> = cfg_select! { target_os = "macos" => Some("cmd-q"), _ => None };

pub fn init(cx: &mut App) {
    cx.bind_keys(bindings());
    cx.on_action(|_: &Quit, cx| cx.quit());
    // macOS 메뉴 막대 — 없으면 ⌘Q 로 끝낼 길이 없다. 메뉴 막대가 없는 OS 에서는 보이지 않는다.
    cx.set_menus([
        Menu::new(APP_NAME).items([MenuItem::action(format!("{APP_NAME} 종료"), Quit)]),
        Menu::new("파일").items([MenuItem::action("새 창", NewWindow)]),
        Menu::new("보기").items([MenuItem::action("전체 화면 전환", ToggleFullscreen)]),
    ]);
}

/// 단축키 — 키 문자열이 틀리면 `KeyBinding::new` 가 앱 시작 때 패닉한다(테스트가 먼저 잡는다).
fn bindings() -> Vec<KeyBinding> {
    let mut bindings = vec![
        KeyBinding::new(FULLSCREEN_KEY, ToggleFullscreen, None),
        KeyBinding::new(NEW_WINDOW_KEY, NewWindow, None),
    ];
    bindings.extend(QUIT_KEY.map(|key| KeyBinding::new(key, Quit, None)));
    bindings
}

#[cfg(test)]
mod tests {
    #[test]
    fn key_bindings_parse() {
        assert!(!super::bindings().is_empty());
    }
}
