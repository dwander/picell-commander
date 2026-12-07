//! 앱 테마 — 팔레트 두 벌(밝음·어두움)을 GPUI Kit 테마 토큰으로 옮긴다.
//!
//! 색은 **여기 팔레트에서만** 바꾼다(규칙 1·10). 화면 코드는 `cx.theme()` 의 토큰만 읽는다.
//!
//! 면은 역할로 나눈다 — 밝기 차례는 테마마다 다르다:
//! - **틀**(`frame` → `title_bar`·`tab_bar`) — 탭줄 바탕.
//! - **탭 호버**(`tab_hover` → `tab`) — 틀 위로 떠오른 고르지 않은 탭. 틀과 본문 사이 톤.
//! - **본문**(`surface` → `background`·`tab_active`·`sidebar`) — 고른 탭·도구줄·사이드바·판 사이 여백이 한 면으로 이어지는
//!   크롬. 가장 넓고 틀에 맞닿아 있어 톤을 눌러 둔다. 가장자리 하이라이트(`surface_highlight`)가 설 자리로 한 단계 밝은
//!   톤을 남긴다 — 밝은 테마도 본문을 흰색보다 살짝 낮춘다.
//! - **우물**(`well` → `list`·`table`) — 작업대(파일 목록 판들 — [`crate::ui::workbench`]). 본문에 파인 자리라 내용이 가장
//!   또렷하다: 어두운 테마는 가장 어둡게, 밝은 테마는 흰색. 우물 머리는 `well_header`(→ `list_head`·`table_head`), 우물 안을
//!   나누는 선은 `well_line` — 본문 경계선(`border`)은 우물 위에서 거의 안 보인다.
//! - **입력칸**(`field`) — 주소줄·검색칸. 본문에서 한 단계 파인 면이라 테두리 없이 읽힌다 — 두 테마 모두 본문보다 어둡다.
//!
//! 상태(호버·고름)는 글자색 계열의 반투명 덧칠이라(`hover`·`selected`) 어느 면 위에서나 같은 세기로 읽힌다 — 면마다 따로
//! 고르지 않는다. 틀 위의 단추 호버만 탭 호버 면을 쓴다(탭과 같은 높이로 떠오른다). 스크롤 막대 손잡이도 같은 반투명 글자색이라
//! 본문·우물 어디서나 보인다.
//!
//! Kit 토큰에 맞는 자리가 없는 색은 [`AppColors`] 로 낸다([`app_colors`]) — 새 앱 고유 색은 거기에 더한다.
//!
//! 외관은 OS 를 따르다가 사이드바의 테마 토글([`toggle_mode`])로 고르면 그 뒤로는 따르지 않는다 — 앱을 끝내면 잊는다.

use gpui::{App, Global, Hsla, Rgba, SharedString, Styled, Window, rems};
use gpui_component::{ActiveTheme as _, Theme, ThemeConfig, ThemeConfigColors, ThemeMode};
use std::rc::Rc;

/// 한 테마의 색 — 면(역할별), 선, 상태 덧칠, 글자, 강조.
struct Palette {
    /// 틀 — 탭줄·창 틀.
    frame: &'static str,
    /// 틀 경계선 — 틀 아래 끝에서 고른 탭 윤곽을 따라 감싼다([`crate::ui::frame_edge`]). 떠 있는 탭의 외곽선도 이 색.
    frame_border: &'static str,
    /// 탭 호버 — 틀 위로 떠오른 고르지 않은 탭, 틀 위 단추의 호버.
    tab_hover: &'static str,
    /// 본문 — 고른 탭·도구줄·사이드바·판 사이 여백.
    surface: &'static str,
    /// 본문 가장자리의 하이라이트 선 — 본문보다 한 단계 밝다([`crate::ui::frame_edge`]). 본문 톤을 바꾸면 같이 맞춘다 —
    /// 본문이 어두울수록 같은 차이도 튀어 보인다.
    surface_highlight: &'static str,
    /// 우물 — 파일 목록 판.
    well: &'static str,
    /// 우물 머리 — Kit 목록·표의 머리 줄.
    well_header: &'static str,
    /// 우물 안의 선 — 판 사이·명령 모음 아래·경로 머리와 열 머리 밑([`crate::ui::divider::Divider::in_well`]).
    well_line: &'static str,
    /// 입력칸 — 주소줄·검색칸 바탕.
    field: &'static str,
    /// 면 사이 경계 — 판 테두리, 구분선([`crate::ui::divider::Divider`]).
    border: &'static str,
    /// 입력칸·단추 테두리, 초점 받은 판 테두리 — 만질 수 있음이 보여야 한다.
    control_border: &'static str,
    /// 호버 덧칠(반투명).
    hover: &'static str,
    /// 고름 덧칠(반투명) — 고른 항목, 스위치 손잡이.
    selected: &'static str,
    /// 스크롤 막대 손잡이(반투명) — 쉴 때, 마우스를 올렸을 때·끌 때. 정하지 않으면 Kit 이 `accent`(여기서는 아주 옅은 호버
    /// 덧칠)로 칠해 밝은 테마에서 거의 안 보였다.
    scrollbar_thumb: &'static str,
    scrollbar_thumb_hover: &'static str,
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
    frame_border: "#101012",
    tab_hover: "#222226",
    surface: "#27272C",
    surface_highlight: "#3D3D44",
    well: "#141416",
    well_header: "#19191C",
    well_line: "#28282E",
    field: "#1D1D21",
    border: "#1C1C20",
    control_border: "#44444C",
    hover: "#FFFFFF0F",
    selected: "#FFFFFF1F",
    scrollbar_thumb: "#FFFFFF38",
    scrollbar_thumb_hover: "#FFFFFF66",
    fg: "#E7E7EA",
    fg_muted: "#9C9CA5",
    accent: "#5B9BFF",
    on_accent: "#FFFFFF",
    danger: "#E5484D",
    on_danger: "#FFFFFF",
    selection: "#5B9BFF40",
};

const LIGHT: Palette = Palette {
    frame: "#DADEE3",
    frame_border: "#C4C9D0",
    tab_hover: "#E5E8EC",
    surface: "#EFF1F4",
    surface_highlight: "#FFFFFF",
    well: "#FFFFFF",
    well_header: "#F7F8FA",
    well_line: "#E3E6EA",
    field: "#E4E7EB",
    border: "#DCE0E5",
    control_border: "#CACFD5",
    hover: "#1E22270B",
    selected: "#1E222717",
    scrollbar_thumb: "#1E222740",
    scrollbar_thumb_hover: "#1E222773",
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

/// Kit 토큰에 맞는 자리가 없는 앱 고유 색 — 팔레트의 같은 이름 칸.
#[derive(Clone, Copy, Debug)]
pub struct AppColors {
    pub surface_highlight: Hsla,
    pub field: Hsla,
    pub well_line: Hsla,
}

/// `text_xs`(0.75rem) 아래 한 단계 — 곁 정보(사이드바 드라이브의 남은 자리)에 쓴다.
const TEXT_2XS: f32 = 0.625;

/// GPUI 글자 크기 헬퍼(`text_xs`·`text_sm`·`text_base`·`text_lg`)에 없는 단계. 글자 크기 단계는 **여기에만** 더한다(규칙 2 — 다른
/// 파일의 `.text_size(..)` 는 소스 규칙이 막는다). 색이 팔레트에만 사는 것과 같다.
pub trait TextSizeExt: Styled {
    fn text_2xs(self) -> Self {
        self.text_size(rems(TEXT_2XS))
    }
}

impl<E: Styled> TextSizeExt for E {}

/// 지금 외관의 앱 고유 색.
pub fn app_colors(cx: &App) -> AppColors {
    let p = palette(cx);
    AppColors { surface_highlight: color(p.surface_highlight), field: color(p.field), well_line: color(p.well_line) }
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
    colors.secondary = c(p.surface);
    colors.secondary_foreground = c(p.fg);
    colors.secondary_hover = c(p.hover);
    colors.secondary_active = c(p.selected);
    colors.accent = c(p.hover);
    colors.accent_foreground = c(p.fg);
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

    colors.sidebar = c(p.surface);
    colors.sidebar_foreground = c(p.fg);
    colors.sidebar_border = c(p.border);
    colors.sidebar_accent = c(p.hover);
    colors.sidebar_accent_foreground = c(p.fg);

    colors.list = c(p.well);
    colors.list_head = c(p.well_header);
    colors.list_hover = c(p.hover);
    colors.list_active = c(p.selected);
    colors.table = c(p.well);
    colors.table_head = c(p.well_header);
    colors.table_hover = c(p.hover);
    colors.table_active = c(p.selected);

    colors.scrollbar_thumb = c(p.scrollbar_thumb);
    colors.scrollbar_thumb_hover = c(p.scrollbar_thumb_hover);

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
            for hex in [palette.surface_highlight, palette.field, palette.well_line] {
                assert!(Rgba::try_from(hex).is_ok(), "{hex}");
            }
        }
    }
}
