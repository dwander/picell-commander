//! 앱 테마 — 팔레트 두 벌(밝음·어두움)을 GPUI Kit 테마 토큰으로 옮긴다.
//!
//! 색은 **여기 팔레트에서만** 바꾼다(규칙 1·10). 화면 코드는 `cx.theme()` 의 토큰만 읽는다.
//!
//! 창 크롬은 크롬 브라우저처럼 세 단으로 읽힌다:
//! - **틀**(`title_bar`) — 탭줄 바탕. 가장 낮은 면.
//! - **탭 호버**(`tab`) — 틀과 본문 사이 톤. 고르지 않은 탭에 마우스를 올렸을 때만 보인다.
//! - **본문**(`background` = `tab_active`) — 고른 탭과 그 아래 도구줄·내용이 한 면으로 이어진다.
//!
//! Kit 토큰에 맞는 자리가 없는 색은 팔레트에서 바로 읽는 함수로 낸다([`surface_highlight`]).
//!
//! 외관은 OS 를 따르다가 사이드바의 테마 토글([`toggle_mode`])로 고르면 그 뒤로는 따르지 않는다 — 앱을 끝내면 잊는다.

use gpui::{App, Global, Hsla, Rgba, SharedString, Window};
use gpui_component::{ActiveTheme as _, Theme, ThemeConfig, ThemeConfigColors, ThemeMode};
use std::rc::Rc;

/// 한 테마의 색 — 바닥(틀)에서 위(본문)로 갈수록 본문 쪽에 가까워진다.
struct Palette {
    /// 탭줄·창 틀.
    frame: &'static str,
    /// 틀 경계선 — 틀 아래 끝, 켜면 고른 탭 윤곽을 따라 감싼다([`crate::ui::frame_edge`]). 떠 있는 탭의 외곽선도 이 색.
    frame_border: &'static str,
    /// 고르지 않은 탭의 호버 면.
    tab_hover: &'static str,
    /// 본문 — 고른 탭·도구줄·내용 바탕.
    surface: &'static str,
    /// 본문 가장자리의 하이라이트 선 — 본문보다 한 단계 밝다([`crate::ui::frame_edge`]).
    surface_highlight: &'static str,
    /// 사이드바 바탕.
    sidebar: &'static str,
    /// 사이드바·목록 항목 호버.
    hover: &'static str,
    /// 패널 경계선.
    border: &'static str,
    /// 입력칸·버튼 테두리 — 만질 수 있음이 보여야 한다.
    control_border: &'static str,
    fg: &'static str,
    fg_muted: &'static str,
    accent: &'static str,
    on_accent: &'static str,
    danger: &'static str,
    on_danger: &'static str,
    selection: &'static str,
}

const DARK: Palette = Palette {
    frame: "#1B1B1E",
    frame_border: "#111113",
    tab_hover: "#26262A",
    surface: "#2C2C31",
    surface_highlight: "#4A4A52",
    sidebar: "#26262A",
    hover: "#36363C",
    border: "#1E1E21",
    control_border: "#45454C",
    fg: "#E7E7EA",
    fg_muted: "#9C9CA5",
    accent: "#5B9BFF",
    on_accent: "#FFFFFF",
    danger: "#E5484D",
    on_danger: "#FFFFFF",
    selection: "#5B9BFF40",
};

const LIGHT: Palette = Palette {
    frame: "#DCE0E5",
    frame_border: "#C7CCD2",
    tab_hover: "#E9ECEF",
    surface: "#FFFFFF",
    // 본문이 이미 가장 밝은 흰색이라 더 밝은 단계가 없다 — 하이라이트는 본문과 같아 보이지 않는다.
    surface_highlight: "#FFFFFF",
    sidebar: "#F3F4F6",
    hover: "#E6E8EB",
    border: "#E1E4E8",
    control_border: "#CDD1D6",
    fg: "#1E2227",
    fg_muted: "#5F6670",
    accent: "#2F6FEB",
    on_accent: "#FFFFFF",
    danger: "#D93036",
    on_danger: "#FFFFFF",
    selection: "#2F6FEB33",
};

/// 지금 외관(밝음·어두움)의 팔레트.
fn palette(cx: &App) -> &'static Palette {
    if cx.theme().is_dark() { &DARK } else { &LIGHT }
}

fn color(hex: &str) -> Hsla {
    Rgba::try_from(hex).map(Into::into).unwrap_or_default()
}

/// 본문 가장자리의 하이라이트 선 색 — 본문보다 한 단계 밝다.
pub fn surface_highlight(cx: &App) -> Hsla {
    color(palette(cx).surface_highlight)
}

/// 팔레트를 Kit 토큰으로 매핑한다. 지정하지 않은 토큰은 Kit 이 기준 색에서 파생한다.
fn build_config(name: &str, mode: ThemeMode, p: &Palette) -> ThemeConfig {
    let c = |hex: &str| Some(SharedString::from(hex.to_string()));
    let mut colors = ThemeConfigColors::default();

    colors.background = c(p.surface);
    colors.foreground = c(p.fg);
    colors.border = c(p.border);
    colors.muted = c(p.tab_hover);
    colors.muted_foreground = c(p.fg_muted);

    colors.primary = c(p.accent);
    colors.primary_foreground = c(p.on_accent);
    colors.secondary = c(p.sidebar);
    colors.secondary_foreground = c(p.fg);
    colors.secondary_hover = c(p.hover);
    colors.accent = c(p.hover);
    colors.accent_foreground = c(p.fg);
    colors.list_hover = c(p.hover);
    colors.input = c(p.control_border);
    colors.ring = c(p.control_border);
    colors.selection = c(p.selection);

    colors.title_bar = c(p.frame);
    colors.title_bar_border = c(p.frame_border);
    colors.tab_bar = c(p.frame);
    colors.tab = c(p.tab_hover);
    colors.tab_foreground = c(p.fg_muted);
    colors.tab_active = c(p.surface);
    colors.tab_active_foreground = c(p.fg);

    colors.sidebar = c(p.sidebar);
    colors.sidebar_foreground = c(p.fg);
    colors.sidebar_border = c(p.border);
    colors.sidebar_accent = c(p.hover);
    colors.sidebar_accent_foreground = c(p.fg);

    colors.danger = c(p.danger);
    colors.danger_foreground = c(p.on_danger);

    // `ThemeConfig` 는 `#[non_exhaustive]` 라 구조체 식을 못 쓴다 — 기본값에서 채운다.
    let mut config = ThemeConfig::default();
    config.name = name.to_string().into();
    config.mode = mode;
    config.colors = colors;
    config
}

/// 테마 두 벌을 등록하고 OS 외관을 따른다. `gpui_component::init` 뒤, 첫 창 전에 부른다.
pub fn init(cx: &mut App) {
    {
        let theme = Theme::global_mut(cx);
        theme.light_theme = Rc::new(build_config("Commander Light", ThemeMode::Light, &LIGHT));
        theme.dark_theme = Rc::new(build_config("Commander Dark", ThemeMode::Dark, &DARK));
        // 바깥 굵은 포커스 링은 끈다 — 포커스는 테두리 색으로 보인다.
        theme.focus_ring = false;
    }
    Theme::sync_system_appearance(None, cx);
}

/// 사용자가 테마 토글로 외관을 골랐다 — 그 뒤로는 OS 외관을 따르지 않는다(앱을 끝내면 잊는다).
struct ChosenByUser;

impl Global for ChosenByUser {}

/// 밝음·어두움을 뒤집는다 — 사이드바의 테마 토글. 모든 창을 다시 그린다.
pub fn toggle_mode(cx: &mut App) {
    let mode = if cx.theme().is_dark() { ThemeMode::Light } else { ThemeMode::Dark };
    cx.set_global(ChosenByUser);
    Theme::change(mode, None, cx);
    cx.refresh_windows();
}

/// OS 외관(밝음·어두움)이 바뀌면 테마를 다시 맞추고 모든 창을 다시 그린다 — 테마 토글로 고른 뒤면 그대로 둔다.
/// 창마다 `observe_window_appearance` 에서 부른다.
pub fn on_system_appearance_changed(window: &mut Window, cx: &mut App) {
    if cx.has_global::<ChosenByUser>() {
        return;
    }
    Theme::sync_system_appearance(Some(window), cx);
    cx.refresh_windows();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_only_colors_parse() {
        for palette in [&DARK, &LIGHT] {
            assert!(Rgba::try_from(palette.surface_highlight).is_ok());
        }
    }
}
