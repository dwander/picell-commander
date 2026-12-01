//! 가상 커서 — 자동화가 누르는 지점과 보낸 키를 창 위에 그린다 (브라우저 가상 커서처럼). picell-gpui 에서 가져왔다.
//!
//! 진짜 커서는 사용자 것이라 움직이지 않는다. 그래서 "지금 Claude 가 어디를 눌렀나" 를 보이려면 앱이 직접
//! 그려야 한다. **파란 테두리 화살촉 + 모양을 따라 번지는 파란 글로우**로 그리고, 누르면 링이 퍼지고, 키 입력은
//! 창 아래쪽에 잠깐 띄운다.
//!
//! - 모든 탭 창에 붙는다 — 창 루트([`gpui_base::Root`])의 플러그인이라 창을 만드는 코드를 건드리지 않는다.
//!   (고스트 창은 Root 를 쓰지 않아 커서가 없다.)
//! - 히트박스가 없어 마우스를 가로채지 않고, 다른 층보다 위에 그린다(`deferred`).
//! - ⚠ 커서가 움직이면 그 창이 한 번 다시 그려진다. "notify 누락" 류(상태는 바뀌었는데 화면이 안 바뀌는 버그)를
//!   확인할 땐 이 재그리기가 버그를 가릴 수 있으니 `cursor off` 로 끄고 본다.

use std::time::{Duration, Instant};

use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, FontWeight, Hsla, IntoElement, LineJoin, ParentElement as _, PathBuilder, PathStyle,
    Pixels, Point, Render, SharedString, StrokeOptions, Styled as _, Task, WeakEntity, Window, WindowId, canvas,
    deferred, div, point, px,
};
use gpui_base::RootPlugin;
use gpui_component::ActiveTheme as _;

/// 다른 `deferred` 층보다 위 — 가상 커서는 항상 맨 위에 보여야 한다.
const LAYER_PRIORITY: usize = 1_000_000;
/// 커서 색 — 파랑. 테마와 무관한 "누가 조작 중인가" 의 표지라 앱 색을 따르지 않는다
/// (규칙 1 의 도메인 고유 색). 어두운·밝은 UI 위에서 다 잘 보이고 화면 녹화에서도 또렷하다.
const CURSOR_BLUE: Hsla = Hsla { h: 217.0 / 360.0, s: 0.91, l: 0.60, a: 1.0 };
/// 화살표 채움 — 파란 테두리 안을 흰색으로 채워 어떤 배경 위에서도 윤곽이 선다.
const ARROW_FILL: Hsla = Hsla { h: 0.0, s: 0.0, l: 1.0, a: 1.0 };

/// 화살표 꼭짓점 (끝점이 원점 = 클릭 지점). 꼬리 없는 화살촉.
const ARROW: [(f32, f32); 4] = [(0.0, 0.0), (0.0, 16.0), (4.6, 12.2), (11.4, 11.6)];
/// 화살표를 그릴 캔버스 여백 — 외곽선·글로우 띠가 캔버스 밖으로 잘리지 않게.
const ARROW_PAD: f32 = 10.0;
const ARROW_BOX: f32 = 38.0;
/// 외곽선 두께.
const ARROW_OUTLINE: f32 = 2.5;

/// 글로우 — 화살표 모양을 따라 두께가 다른 옅은 띠를 겹쳐 그린다. 안쪽일수록 여러 겹이 쌓여 진해진다.
const GLOW_WIDTHS: [f32; 6] = [18.0, 15.0, 12.0, 9.5, 7.0, 5.0];
const GLOW_LAYER_ALPHA: f32 = 0.08;

/// 누르고 있는 동안 끝점에 두르는 링 반지름.
const PRESS_RING: f32 = 7.0;
/// 놓을 때 퍼지는 링.
const RIPPLE_FROM: f32 = 7.0;
const RIPPLE_TO: f32 = 26.0;
const RIPPLE_DURATION: Duration = Duration::from_millis(450);

/// 키 표시 — 이만큼 또렷하게 있다가 사라진다.
const KEYCAP_HOLD: Duration = Duration::from_millis(1200);
const KEYCAP_FADE: Duration = Duration::from_millis(350);
/// 창 아래 가장자리에서 띄우는 거리.
const KEYCAP_BOTTOM: f32 = 40.0;

/// 가상 마우스 — 진짜 마우스처럼 **한 번에 한 창**에만 있다.
#[derive(Clone)]
struct Pointer {
    window: WindowId,
    position: Point<Pixels>,
    pressed: bool,
    released_at: Option<Instant>,
}

#[derive(Clone)]
struct Keycap {
    window: WindowId,
    label: SharedString,
    shown_at: Instant,
}

/// 오버레이를 얼마나 보일지.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    /// 화살표·키 표시 전부 — 지켜보는 사람용.
    All,
    /// 화살표·클릭 링만 — 스크린샷용. 키 표시는 창 아래쪽을 가려서 확인하려는 UI 를 덮는다.
    PointerOnly,
    Off,
}

/// 오버레이 상태 (자동화 모드에서만 존재하는 전역).
pub struct OverlayState {
    display: Display,
    pointer: Option<Pointer>,
    keycap: Option<Keycap>,
    views: Vec<WeakEntity<VirtualCursor>>,
}

impl gpui::Global for OverlayState {}

/// 창을 만들기 **전에** 호출 — 플러그인은 등록 뒤에 생기는 창에만 붙는다.
pub fn install(cx: &mut App) {
    cx.set_global(OverlayState { display: Display::All, pointer: None, keycap: None, views: Vec::new() });
    gpui_base::Root::register_plugin::<VirtualCursor>(cx, VirtualCursor::new);
}

/// 커서를 `window` 의 `position`(논리 픽셀)으로 옮긴다. `pressed` = 버튼을 누른 상태.
pub fn point_at(window: &Window, position: Point<Pixels>, pressed: bool, cx: &mut App) {
    let id = window.window_handle().window_id();
    update_shown(cx, |state| {
        let was_pressed = state.pointer.as_ref().is_some_and(|p| p.window == id && p.pressed);
        let released_at = if was_pressed && !pressed {
            Some(Instant::now())
        } else {
            state.pointer.as_ref().filter(|p| p.window == id).and_then(|p| p.released_at)
        };
        state.pointer = Some(Pointer { window: id, position, pressed, released_at });
    });
}

/// 보낸 키 조합·입력 텍스트를 창 아래에 잠깐 띄운다.
pub fn show_keys(window: &Window, label: impl Into<SharedString>, cx: &mut App) {
    let id = window.window_handle().window_id();
    let label = label.into();
    update_shown(cx, |state| {
        state.keycap = Some(Keycap { window: id, label, shown_at: Instant::now() });
    });
}

/// 표시 정도를 바꾼다. 이전 값을 돌려준다(스크린샷용으로 잠깐 줄였다 되돌릴 때).
pub fn set_display(display: Display, cx: &mut App) -> Display {
    let mut previous = display;
    update(cx, |state| {
        previous = state.display;
        state.display = display;
    });
    previous
}

pub fn display(cx: &App) -> Display {
    cx.global::<OverlayState>().display
}

/// 상태를 바꾸고 **모든 창의** 오버레이를 다시 그린다 — 커서가 다른 창으로 옮겨 가면 이전 창에서도
/// 지워져야 하므로 바뀐 창만 골라 그릴 수 없다. (변경은 명령 단위라 드물다.)
fn update(cx: &mut App, f: impl FnOnce(&mut OverlayState)) {
    let views = {
        let state = cx.global_mut::<OverlayState>();
        f(state);
        state.views.retain(|view| view.upgrade().is_some());
        state.views.clone()
    };
    for view in views {
        let _ = view.update(cx, |_, cx| cx.notify());
    }
}

/// 커서·키 표시를 바꾼다 — 꺼져 있으면(`cursor off`) 그릴 것이 없으니 적지도 알리지도 않는다
/// (적거나 알리면 창 루트가 다시 그려져 실제 앱에 없는 재빌드가 섞인다).
fn update_shown(cx: &mut App, f: impl FnOnce(&mut OverlayState)) {
    if display(cx) != Display::Off {
        update(cx, f);
    }
}

/// 창 하나에 붙는 오버레이 뷰.
pub struct VirtualCursor {
    window: WindowId,
    /// 키 표시가 사라지기 시작할 때 다시 그리게 깨우는 타이머 (그 전엔 프레임을 요청하지 않는다).
    /// 어느 키 표시(`shown_at`)를 위해 건 것인지 같이 들어 렌더마다 다시 걸지 않는다.
    wake: Option<(Instant, Task<()>)>,
}

impl RootPlugin for VirtualCursor {}

impl VirtualCursor {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let weak = cx.weak_entity();
        cx.global_mut::<OverlayState>().views.push(weak);
        Self { window: window.window_handle().window_id(), wake: None }
    }

    fn wake_once(&mut self, key: Instant, delay: Duration, cx: &mut Context<Self>) {
        if self.wake.as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        });
        self.wake = Some((key, task));
    }
}

impl Render for VirtualCursor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = cx.global::<OverlayState>();
        let display = state.display;
        let pointer = state.pointer.clone().filter(|p| display != Display::Off && p.window == self.window);
        let keycap = state.keycap.clone().filter(|k| display == Display::All && k.window == self.window);
        let now = Instant::now();
        let reduce_motion = cx.reduce_motion();

        // 링: 놓은 뒤 RIPPLE_DURATION 동안 퍼진다 (모션 줄이기면 생략).
        let ripple = pointer
            .as_ref()
            .and_then(|p| p.released_at)
            .map(|at| now.duration_since(at).as_secs_f32() / RIPPLE_DURATION.as_secs_f32())
            .filter(|t| *t < 1.0 && !reduce_motion);

        // 키 표시: HOLD 동안 그대로, 이후 FADE 동안 흐려진다.
        let keycap_opacity = keycap.as_ref().and_then(|k| {
            let elapsed = now.duration_since(k.shown_at);
            if elapsed < KEYCAP_HOLD {
                self.wake_once(k.shown_at, KEYCAP_HOLD - elapsed, cx);
                Some(1.0)
            } else if elapsed < KEYCAP_HOLD + KEYCAP_FADE && !reduce_motion {
                Some(1.0 - (elapsed - KEYCAP_HOLD).as_secs_f32() / KEYCAP_FADE.as_secs_f32())
            } else {
                None
            }
        });
        let fading = keycap_opacity.is_some_and(|o| o < 1.0);
        if ripple.is_some() || fading {
            window.request_animation_frame();
        }

        let keycap = keycap.zip(keycap_opacity);
        // 그릴 것이 없으면(`cursor off` 등) 층 자체를 붙이지 않는다 — 늘 붙어 있는 `deferred` 는 gpui-fast 가
        // 루트를 지난 프레임에서 복사하지 못하게 한다.
        if pointer.is_none() && keycap.is_none() {
            return div().into_any_element();
        }
        let layer = div()
            .absolute()
            .inset_0()
            .when_some(pointer, |el, p| el.child(pointer_element(&p, ripple)))
            .when_some(keycap, |el, (k, opacity)| el.child(keycap_element(k.label, opacity, cx)));
        div().absolute().inset_0().child(deferred(layer).with_priority(LAYER_PRIORITY)).into_any_element()
    }
}

fn pointer_element(p: &Pointer, ripple: Option<f32>) -> AnyElement {
    let ring = |radius: f32, color: Hsla| {
        div()
            .absolute()
            .left(px(-radius))
            .top(px(-radius))
            .size(px(radius * 2.0))
            .rounded_full()
            .border_2()
            .border_color(color)
    };

    div()
        .absolute()
        .left(p.position.x)
        .top(p.position.y)
        .when_some(ripple, |el, t| {
            // 바깥으로 빠르게 퍼지다 느려지며 사라진다 (ease-out).
            let eased = 1.0 - (1.0 - t).powi(3);
            let radius = RIPPLE_FROM + (RIPPLE_TO - RIPPLE_FROM) * eased;
            el.child(ring(radius, CURSOR_BLUE.opacity(1.0 - t)))
        })
        .when(p.pressed, |el| el.child(ring(PRESS_RING, CURSOR_BLUE)))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let origin = bounds.origin + point(px(ARROW_PAD), px(ARROW_PAD));
                    let arrow = |mut builder: PathBuilder| {
                        for (i, (x, y)) in ARROW.iter().enumerate() {
                            let p = origin + point(px(*x), px(*y));
                            if i == 0 { builder.move_to(p) } else { builder.line_to(p) }
                        }
                        builder.close();
                        builder.build()
                    };
                    // 글로우 띠 → 외곽선 → 채움 순. 아래 층의 안쪽 절반이 위 층에 덮여 바깥 테두리만 남는다.
                    for width in GLOW_WIDTHS {
                        let options =
                            StrokeOptions { line_width: width, line_join: LineJoin::Round, ..StrokeOptions::default() };
                        let builder = PathBuilder::fill().with_style(PathStyle::Stroke(options));
                        if let Ok(path) = arrow(builder) {
                            window.paint_path(path, CURSOR_BLUE.opacity(GLOW_LAYER_ALPHA));
                        }
                    }
                    if let Ok(path) = arrow(PathBuilder::stroke(px(ARROW_OUTLINE))) {
                        window.paint_path(path, CURSOR_BLUE);
                    }
                    if let Ok(path) = arrow(PathBuilder::fill()) {
                        window.paint_path(path, ARROW_FILL);
                    }
                },
            )
            .absolute()
            .left(px(-ARROW_PAD))
            .top(px(-ARROW_PAD))
            .size(px(ARROW_BOX)),
        )
        .into_any_element()
}

/// 키 표시 알약 — 떠 있는 요소라 불투명 바탕(팝오버 면) 위에 올린다.
fn keycap_element(label: SharedString, opacity: f32, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom(px(KEYCAP_BOTTOM))
        .flex()
        .justify_center()
        .opacity(opacity)
        .child(
            div()
                .rounded_full()
                .bg(theme.popover)
                .border_1()
                .border_color(theme.border)
                .text_color(theme.popover_foreground)
                .shadow_md()
                .font_weight(FontWeight::SEMIBOLD)
                .whitespace_nowrap()
                .text_sm()
                .px_3()
                .py_1()
                .child(label),
        )
        .into_any_element()
}
