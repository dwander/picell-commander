//! PiCell Commander — 토탈 커맨더 · 윈도우 탐색기 · 맥 파인더를 엮은 파일 관리자.
//!
//! 지금은 **UI 프로토타입**이다: 커스텀 타이틀바, 크롬식 작업공간 탭, 창을 넘나드는 탭 끌기(떼어 내기·합치기).
//! 파일 목록은 목업이다. 사이드바는 실제 폴더·드라이브·클라우드를 보여 준다([`places`]).

// 릴리스는 콘솔 창 없이.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets;
mod data_dir;
mod dev_automation;
mod places;
mod platform;
#[cfg(test)]
mod source_rules;
mod tabs;
mod theme;
mod ui;
mod workspace;

fn main() {
    gpui_platform::application().with_assets(assets::Assets).run(|cx| {
        gpui_component::init(cx);
        theme::init(cx);
        tabs::init(cx);
        places::init(cx);
        ui::layout_memory::init(cx);
        app::init(cx);
        // 자동화 채널(디버그 빌드 + COMMANDER_AUTOMATION) — 가상 커서가 창 루트 플러그인이라 첫 창보다 먼저.
        dev_automation::init(cx);
        app::open_first_window(cx);
        // 자동화 인스턴스는 사용자가 쓰던 앱의 포커스를 뺏지 않는다 — 끝낼 땐 프로세스를 끝낸다.
        if !dev_automation::enabled() {
            cx.activate(true);
        }
    });
}
