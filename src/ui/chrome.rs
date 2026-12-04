//! 창 크롬(타이틀바) 치수 — 타이틀바 렌더와 탭줄 배치 계산([`crate::tabs::layout`])이 같은 값을 본다.
//!
//! 탭줄은 레이아웃 엔진이 아니라 이 치수로 **직접** 배치한다. 그래야 다른 창의 탭줄 위치를 그 창을
//! 그리지 않고도 계산할 수 있다(창을 넘나드는 탭 끌기의 판정, [`crate::tabs::drag`]).
//! 그래서 타이틀바 요소의 크기는 전부 여기 상수로만 정한다 — 렌더 쪽에서 따로 재지 않는다.

/// 타이틀바 높이(px) — 탭 몸통의 아래 끝이 이 선(= 도구줄 위 끝)에 닿는다.
pub const TITLE_BAR_H: f32 = 40.0;

/// macOS 신호등(닫기·최소화·확대)이 왼쪽 위에서 차지하는 폭(px). 그 외 OS 는 창 조절 버튼이 오른쪽이라 없다 (규칙 12).
const TRAFFIC_LIGHTS_W: f32 = cfg_select! { target_os = "macos" => 78.0, _ => 0.0 };

/// 창 왼쪽 끝에서 사이드바 토글 칸까지 비워 둘 폭(px). macOS 는 전체화면에서 신호등을 감추므로(마우스를 화면 위로 올려야
/// 잠깐 나온다) 그때까지 비워 두면 탭줄이 이유 없이 밀려 보인다.
pub const fn leading_inset(fullscreen: bool) -> f32 {
    if fullscreen { 0.0 } else { TRAFFIC_LIGHTS_W }
}

/// macOS 신호등 첫 단추의 위치(px) — 타이틀바 세로 가운데에 오게 한다.
pub const TRAFFIC_LIGHT_X: f32 = 14.0;
pub const TRAFFIC_LIGHT_Y: f32 = 13.0;

/// 사이드바 토글 단추가 앉는 칸의 폭(px).
pub const SIDEBAR_TOGGLE_SLOT_W: f32 = 44.0;

/// Windows 창 조절 단추(최소화·최대화·닫기) 하나의 폭(px) — OS 기본 캡션 단추와 같은 폭.
pub const WINDOW_CONTROL_W: f32 = 46.0;

/// 앱이 창 조절 단추(최소화·최대화·닫기)를 직접 그리는가 — Windows. macOS 는 OS 가 신호등을 그린다 (규칙 12).
pub const DRAWS_WINDOW_CONTROLS: bool = cfg_select! { target_os = "windows" => true, _ => false };

/// 타이틀바 빈 자리를 끌 때 앱이 창 이동을 시작해야 하는가 — macOS(`app_owns_titlebar_drag`). Windows 는 그 자리를
/// 제목 표시줄(HTCAPTION)로 알리면 OS 가 옮긴다.
pub const APP_STARTS_WINDOW_MOVE: bool = cfg_select! { target_os = "macos" => true, _ => false };

/// 창 조절 단추 묶음 폭(px). 앱이 그리지 않으면 오른쪽에 아무것도 없다.
pub const WINDOW_CONTROLS_W: f32 = if DRAWS_WINDOW_CONTROLS { 3.0 * WINDOW_CONTROL_W } else { 0.0 };

/// 탭줄 오른쪽 끝과 창 조절 단추 사이에 늘 남겨 두는 빈 자리(px) — 탭이 꽉 차도 창을 끌 수 있게.
pub const DRAG_RESERVE_W: f32 = 56.0;

/// 크롬의 가는 선 한 줄 두께(px) — 틀 경계([`super::frame_edge`])·구분선([`super::divider`]). 배율에 맞춰 물리 px 정수로
/// 고친 값은 [`hairline_width`].
pub const HAIRLINE_W: f32 = 1.0;

/// 그 배율에서 가는 선 한 줄 두께(논리 px) — 물리 px 정수로 맞춘다(반은 버리고, 한 줄은 남긴다 — GPUI 가 길이를 반올림하는
/// 방식과 같다). 타이틀바의 곧은 선(레이아웃 길이)과 탭 윤곽(벡터 경로 — 반올림되지 않는다)이 이 값을 같이 써야
/// 이음매에서 두께가 맞고, 구분선도 같은 값이라 크롬의 모든 선이 같은 굵기다.
pub fn hairline_width(scale_factor: f32) -> f32 {
    (HAIRLINE_W * scale_factor - 0.5).ceil().max(1.0) / scale_factor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hairline_is_whole_device_pixels() {
        for (scale, device_px) in [(1.0, 1.0), (1.25, 1.0), (1.5, 1.0), (1.75, 2.0), (2.0, 2.0), (3.0, 3.0)] {
            assert!((hairline_width(scale) * scale - device_px).abs() < 1e-5, "배율 {scale}");
        }
    }
}
