//! PiCell Commander — 토탈 커맨더 · 윈도우 탐색기 · 맥 파인더를 엮은 파일 관리자.
//!
//! 지금은 **UI 프로토타입**이다: 커스텀 타이틀바, 크롬식 작업공간 탭, 창을 넘나드는 탭 끌기(떼어 내기·합치기).
//! 파일 목록·사이드바는 목업이다.

// 릴리스는 콘솔 창 없이.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod assets;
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
        app::init(cx);
        app::open_first_window(cx);
        cx.activate(true);
    });
}
