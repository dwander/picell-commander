//! 메인 스레드 쪽 — 명령을 GPUI 입력 이벤트로 바꿔 창에 **직접** 넣는다 (`Window::dispatch_event`). picell-gpui 에서 가져왔다.
//!
//! OS 입력 큐를 거치지 않으므로 진짜 커서·포커스·키보드 상태를 건드리지 않는다. 대신 OS 가
//! 해 주던 일은 여기서 흉내 낸다:
//! - **누름과 뗌 사이에 프레임이 한 번 그려져야 한다.** GPUI 는 눌린 상태를 그리는 페인트
//!   단계에서 mouse-up(클릭) 리스너를 건다 — 같은 틱에 down/up 을 넣으면 클릭이 안 된다.
//! - **수정자는 이벤트에 실어 보낸다.** 키보드 전역 상태를 읽는 OS 경로가 아니라서 Shift 조합도 그대로 들어간다.
//! - 키는 반드시 **뗌까지** 보낸다 — 키다운에 타이머를 걸고 키업에 취소하는 핸들러가 있다.
//! - **누른 창이 끝까지 받는다** — OS 의 마우스 캡처처럼, 누른 뒤의 이동·뗌은 좌표가 창 밖이어도 그 창으로 간다.
//!   탭을 창 밖으로 끌어내는 시험이 이 성질에 기댄다.

use std::time::{Duration, Instant};

use futures::StreamExt as _;
use futures::channel::{mpsc::UnboundedReceiver, oneshot};
use gpui::{
    AnyWindowHandle, App, AppContext as _, AsyncApp, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, ModifiersChangedEvent,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, Pixels, Point, ScrollDelta,
    ScrollEvent, TouchPhase, Window, point, px,
};
use serde_json::{Value, json};

use super::capture::{self, NativeWindow};
use super::cursor::{self, Display};
use super::focus_guard;
use super::protocol::{Command, DEFAULT_WAIT_FRAMES, HOST_OS, ScrollDir};

/// 최소화·클로킹된 창은 프레임이 오지 않는다 — 영영 기다리지 않게.
const FRAME_TIMEOUT: Duration = Duration::from_secs(1);
/// OS 키 반복을 흉내 낸 값 (Windows 기본 설정 근처).
const KEY_REPEAT_DELAY: Duration = Duration::from_millis(500);
const KEY_REPEAT_INTERVAL: Duration = Duration::from_millis(33);
/// 휠 한 칸이 굴리는 줄 수 — OS 기본값(Windows "한 번에 3줄").
const LINES_PER_NOTCH: f32 = 3.0;
/// 입력 텍스트를 키 표시에 띄울 때 자르는 길이.
const TYPED_LABEL_MAX_CHARS: usize = 24;

pub enum Op {
    Run(Command),
    /// 스크린샷 직전 준비 — 오버레이를 화살표만(또는 전부 숨김)으로 줄이고, 그려질 때까지
    /// 기다린 뒤 창 핸들을 준다. 캡처 자체는 서버 스레드가 한다 (capture.rs 의 UI 스레드 금지 참고).
    PrepareShot { cursor: bool },
    /// 캡처 뒤 오버레이 표시를 되돌린다.
    RestoreDisplay(Display),
}

pub enum Outcome {
    Json(Value),
    Capture(CaptureTarget),
}

pub struct CaptureTarget {
    pub native: NativeWindow,
    pub scale: f32,
    /// 캡처 뒤 되돌릴 오버레이 표시 (줄였을 때만).
    pub restore_display: Option<Display>,
}

pub struct Request {
    pub op: Op,
    pub reply: std::sync::mpsc::Sender<Result<Outcome, String>>,
}

/// 요청을 하나씩 순서대로 실행한다 — 명령 사이의 프레임 대기가 섞이지 않게.
pub async fn run(mut requests: UnboundedReceiver<Request>, cx: &mut AsyncApp) {
    let mut driver = Driver::default();
    while let Some(request) = requests.next().await {
        // 명령이 연 창이 사용자 창의 포커스를 가져가면 되돌려 준다 (명령 전후 잠깐).
        focus_guard::arm();
        let result = match request.op {
            Op::PrepareShot { cursor } => driver.prepare_shot(cursor, cx).await,
            Op::RestoreDisplay(display) => {
                cx.update(|cx| cursor::set_display(display, cx));
                Ok(Outcome::Json(Value::Null))
            }
            Op::Run(command) => driver.run(command, cx).await.map(Outcome::Json),
        };
        focus_guard::arm();
        let _ = request.reply.send(result);
    }
}

#[derive(Default)]
struct Driver {
    /// 명령을 받을 창. 없거나 닫혔으면 첫 창.
    target: Option<AnyWindowHandle>,
    /// `down` 으로 누른 채인 버튼 — 그동안의 `move` 는 드래그가 된다.
    pressed: Option<MouseButton>,
}

impl Driver {
    async fn run(&mut self, command: Command, cx: &mut AsyncApp) -> Result<Value, String> {
        match command {
            Command::Ping => Ok(json!("pong")),
            Command::Windows => self.list_windows(cx),
            Command::Target(query) => self.set_target(&query, cx),
            Command::Move { x, y } => {
                let h = self.window(cx)?;
                let pos = logical(h, x, y, cx)?;
                self.mouse_move(h, pos, Modifiers::default(), cx)?;
                settle(h, cx).await;
                Ok(Value::Null)
            }
            Command::Down { x, y, button } => {
                let h = self.window(cx)?;
                let pos = logical(h, x, y, cx)?;
                self.mouse_move(h, pos, Modifiers::default(), cx)?;
                mouse_button(h, pos, button, true, 1, Modifiers::default(), cx)?;
                self.pressed = Some(button);
                settle(h, cx).await;
                Ok(Value::Null)
            }
            Command::Up { x, y, button } => {
                let h = self.window(cx)?;
                let pos = logical(h, x, y, cx)?;
                self.mouse_move(h, pos, Modifiers::default(), cx)?;
                self.pressed = None;
                unless_closed(mouse_button(h, pos, button, false, 1, Modifiers::default(), cx))?;
                settle(h, cx).await;
                Ok(Value::Null)
            }
            Command::Click { x, y, button, count, modifiers } => {
                let h = self.window(cx)?;
                let pos = logical(h, x, y, cx)?;
                with_modifiers(h, modifiers, cx, async |cx| {
                    self.mouse_move(h, pos, modifiers, cx)?;
                    settle(h, cx).await;
                    for n in 1..=count {
                        // 첫 클릭이 창을 닫았으면(닫기 버튼 등) 두 번째 클릭은 받을 창이 없다.
                        if n > 1 && !is_open(h, cx) {
                            break;
                        }
                        mouse_button(h, pos, button, true, n, modifiers, cx)?;
                        settle(h, cx).await;
                        unless_closed(mouse_button(h, pos, button, false, n, modifiers, cx))?;
                        settle(h, cx).await;
                    }
                    Ok(())
                })
                .await?;
                Ok(Value::Null)
            }
            Command::Drag { from, to, steps, button, modifiers, screen } => {
                let h = self.window(cx)?;
                // 화면 공간 끌기는 걸음마다 그 점을 창의 **지금** 자리 기준으로 바꾼다 — 실제 OS 가 마우스 메시지 좌표를
                // 그 순간의 창 위치로 주는 것과 같다. 창 좌표 끌기는 창이 움직여도 같은 창 좌표를 그대로 보낸다.
                let at = |p: (f32, f32), cx: &mut AsyncApp| {
                    if screen { from_screen(h, p.0, p.1, cx) } else { logical(h, p.0, p.1, cx) }
                };
                let start = at(from, cx)?;
                let result = with_modifiers(h, modifiers, cx, async |cx| {
                    self.mouse_move(h, start, modifiers, cx)?;
                    settle(h, cx).await;
                    mouse_button(h, start, button, true, 1, modifiers, cx)?;
                    self.pressed = Some(button);
                    settle(h, cx).await;
                    // 한 걸음마다 그려지게 둔다 — 드래그 시작 임계값·드롭 대상 호버를 페인트에서 거는 위젯이 있다.
                    let mut last = start;
                    for i in 1..=steps {
                        let t = i as f32 / steps as f32;
                        let p = (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
                        // 앞 걸음에 창이 닫혔으면(빈 창 합치기) 남은 걸음은 보낼 곳이 없다.
                        let Ok(pos) = at(p, cx) else { break };
                        last = pos;
                        unless_closed(self.mouse_move(h, pos, modifiers, cx))?;
                        settle(h, cx).await;
                    }
                    self.pressed = None;
                    let end = at(to, cx).unwrap_or(last);
                    unless_closed(mouse_button(h, end, button, false, 1, modifiers, cx))?;
                    settle(h, cx).await;
                    Ok(())
                })
                .await;
                self.pressed = None;
                result.map(|_| Value::Null)
            }
            Command::Scroll { x, y, dir, notches, modifiers } => {
                let h = self.window(cx)?;
                let pos = logical(h, x, y, cx)?;
                // GPUI 부호: +y = 휠을 위로(앞으로) 굴림, +x = 왼쪽 (Windows WM_MOUSEHWHEEL 변환과 같다).
                let delta = match dir {
                    ScrollDir::Up => point(0.0, LINES_PER_NOTCH),
                    ScrollDir::Down => point(0.0, -LINES_PER_NOTCH),
                    ScrollDir::Left => point(LINES_PER_NOTCH, 0.0),
                    ScrollDir::Right => point(-LINES_PER_NOTCH, 0.0),
                };
                with_modifiers(h, modifiers, cx, async |cx| {
                    self.mouse_move(h, pos, modifiers, cx)?;
                    settle(h, cx).await;
                    for _ in 0..notches {
                        dispatch(
                            h,
                            PlatformInput::Scroll(ScrollEvent {
                                position: pos,
                                delta: ScrollDelta::Lines(delta),
                                modifiers,
                                touch_phase: TouchPhase::Moved,
                                ..Default::default()
                            }),
                            cx,
                        )?;
                        wait_frames(h, 1, cx).await;
                    }
                    settle(h, cx).await;
                    Ok(())
                })
                .await?;
                Ok(Value::Null)
            }
            Command::Keys(keys) => {
                let h = self.window(cx)?;
                let label = keys.iter().map(keystroke_label).collect::<Vec<_>>().join("  ");
                with_window(h, cx, |window, cx| cursor::show_keys(window, label, cx))?;
                for keystroke in keys {
                    press_key(h, keystroke, None, cx).await?;
                }
                settle(h, cx).await;
                Ok(Value::Null)
            }
            Command::Hold { keystroke, ms } => {
                let h = self.window(cx)?;
                let label = format!("{} · {ms}ms", keystroke_label(&keystroke));
                with_window(h, cx, |window, cx| cursor::show_keys(window, label, cx))?;
                press_key(h, keystroke, Some(Duration::from_millis(ms)), cx).await?;
                settle(h, cx).await;
                Ok(Value::Null)
            }
            Command::Type(text) => {
                let h = self.window(cx)?;
                with_window(h, cx, |window, cx| {
                    for ch in text.chars() {
                        let keystroke = char_keystroke(ch);
                        // 키다운 → (바인딩이 안 먹으면) 입력 핸들러로 글자 입력. 실제 WM_KEYDOWN→WM_CHAR 순서와 같다.
                        window.dispatch_keystroke(keystroke.clone(), cx);
                        window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
                    }
                    cursor::show_keys(window, typed_label(&text), cx);
                })?;
                settle(h, cx).await;
                Ok(Value::Null)
            }
            Command::Wait { frames } => {
                let h = self.window(cx)?;
                wait_frames(h, frames, cx).await;
                Ok(Value::Null)
            }
            Command::Cursor(on) => {
                let display = if on { Display::All } else { Display::Off };
                cx.update(|cx| cursor::set_display(display, cx));
                if let Ok(h) = self.window(cx) {
                    settle(h, cx).await;
                }
                Ok(Value::Null)
            }
            // 캡처는 UI 스레드에서 하면 안 돼 서버가 PrepareShot 으로 쪼개 보낸다.
            Command::Shot { .. } => Err("shot 은 서버가 처리한다".into()),
        }
    }

    async fn prepare_shot(&mut self, show_cursor: bool, cx: &mut AsyncApp) -> Result<Outcome, String> {
        let h = self.window(cx)?;
        let current = cx.update(|cx| cursor::display(cx));
        let wanted = match (show_cursor, current) {
            (_, Display::Off) | (false, _) => Display::Off,
            (true, _) => Display::PointerOnly,
        };
        let restore_display = (wanted != current).then(|| {
            cx.update(|cx| cursor::set_display(wanted, cx));
            current
        });
        settle(h, cx).await;
        let native = with_window(h, cx, |window, _| {
            capture::native_window(window).map(|native| (native, window.scale_factor()))
        });
        match native {
            Ok(Some((native, scale))) => Ok(Outcome::Capture(CaptureTarget { native, scale, restore_display })),
            failed => {
                if let Some(previous) = restore_display {
                    cx.update(|cx| cursor::set_display(previous, cx));
                }
                Err(failed.err().unwrap_or_else(|| "이 OS 에서는 창 핸들을 얻을 수 없다".into()))
            }
        }
    }

    fn window(&mut self, cx: &mut AsyncApp) -> Result<AnyWindowHandle, String> {
        let windows = cx.update(|cx| cx.windows());
        if let Some(target) = self.target.filter(|t| windows.contains(t)) {
            return Ok(target);
        }
        // 창 슬롯은 생성 순서라 첫 창이 처음 연 창이다.
        let first = *windows.first().ok_or("열린 창이 없다")?;
        self.target = Some(first);
        Ok(first)
    }

    fn list_windows(&mut self, cx: &mut AsyncApp) -> Result<Value, String> {
        let target = self.window(cx).ok();
        let handles = cx.update(|cx| cx.windows());
        let list = handles
            .into_iter()
            .filter_map(|h| {
                with_window(h, cx, |window, _| {
                    let scale = window.scale_factor();
                    let size = window.viewport_size();
                    let origin = crate::platform::to_screen(window, Point::default());
                    json!({
                        "id": h.window_id().as_u64(),
                        "title": capture::window_title(window),
                        // shot·click 과 같은 좌표계(물리 픽셀)로 알려 준다.
                        "width": (size.width.as_f32() * scale).round(),
                        "height": (size.height.as_f32() * scale).round(),
                        // 화면 공간 원점 — 창 사이 끌기 시험에서 다른 창 좌표를 이 창 좌표로 옮길 때 쓴다.
                        "x": origin.x.as_f32().round(),
                        "y": origin.y.as_f32().round(),
                        "scale": scale,
                        "active": window.is_window_active(),
                        "target": Some(h) == target,
                    })
                })
                .ok()
            })
            .collect();
        Ok(Value::Array(list))
    }

    fn set_target(&mut self, query: &str, cx: &mut AsyncApp) -> Result<Value, String> {
        let handles = cx.update(|cx| cx.windows());
        let needle = query.trim().to_lowercase();
        let found = if needle == "main" {
            handles.first().copied()
        } else if let Ok(id) = needle.parse::<u64>() {
            handles.iter().copied().find(|h| h.window_id().as_u64() == id)
        } else {
            handles.iter().copied().find(|h| {
                with_window(*h, cx, |window, _| capture::window_title(window).to_lowercase().contains(&needle))
                    .unwrap_or(false)
            })
        };
        let h = found.ok_or_else(|| format!("창을 찾지 못했다: {query} (windows 로 목록 확인)"))?;
        self.target = Some(h);
        let title = with_window(h, cx, |window, _| capture::window_title(window))?;
        Ok(json!({ "id": h.window_id().as_u64(), "title": title }))
    }

    fn mouse_move(
        &self,
        h: AnyWindowHandle,
        position: Point<Pixels>,
        modifiers: Modifiers,
        cx: &mut AsyncApp,
    ) -> Result<(), String> {
        let pressed_button = self.pressed;
        with_window(h, cx, |window, cx| {
            window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button, modifiers }), cx);
            cursor::point_at(window, position, pressed_button.is_some(), cx);
        })
    }
}

const WINDOW_CLOSED: &str = "대상 창이 닫혔다";

fn with_window<R>(h: AnyWindowHandle, cx: &mut AsyncApp, f: impl FnOnce(&mut Window, &mut App) -> R) -> Result<R, String> {
    cx.update_window(h, |_, window, cx| f(window, cx)).map_err(|_| WINDOW_CLOSED.to_string())
}

/// 앞선 입력(닫기 단추·탭을 다른 창으로 옮겨 빈 창이 닫힘)으로 창이 닫혔으면 뒤따르는 이동·뗌은 보낼 곳이 없을
/// 뿐 실패가 아니다.
fn unless_closed(result: Result<(), String>) -> Result<(), String> {
    match result {
        Err(e) if e == WINDOW_CLOSED => Ok(()),
        other => other,
    }
}

fn is_open(h: AnyWindowHandle, cx: &mut AsyncApp) -> bool {
    cx.update(|cx| cx.windows().contains(&h))
}

fn dispatch(h: AnyWindowHandle, event: PlatformInput, cx: &mut AsyncApp) -> Result<(), String> {
    with_window(h, cx, |window, cx| {
        window.dispatch_event(event, cx);
    })
}

/// 스크린샷 픽셀(물리) → GPUI 논리 좌표.
fn logical(h: AnyWindowHandle, x: f32, y: f32, cx: &mut AsyncApp) -> Result<Point<Pixels>, String> {
    with_window(h, cx, |window, _| {
        let scale = window.scale_factor();
        point(px(x / scale), px(y / scale))
    })
}

/// 화면 공간 점(`windows` 의 x·y 좌표계) → 이 창의 지금 자리 기준 논리 좌표.
fn from_screen(h: AnyWindowHandle, x: f32, y: f32, cx: &mut AsyncApp) -> Result<Point<Pixels>, String> {
    with_window(h, cx, |window, _| crate::platform::from_screen(window, point(px(x), px(y))))
}

fn mouse_button(
    h: AnyWindowHandle,
    position: Point<Pixels>,
    button: MouseButton,
    down: bool,
    click_count: usize,
    modifiers: Modifiers,
    cx: &mut AsyncApp,
) -> Result<(), String> {
    with_window(h, cx, |window, cx| {
        let event = if down {
            PlatformInput::MouseDown(MouseDownEvent { button, position, modifiers, click_count, first_mouse: false })
        } else {
            PlatformInput::MouseUp(MouseUpEvent { button, position, modifiers, click_count })
        };
        window.dispatch_event(event, cx);
        cursor::point_at(window, position, down, cx);
    })
}

fn set_modifiers(h: AnyWindowHandle, modifiers: Modifiers, cx: &mut AsyncApp) -> Result<(), String> {
    dispatch(
        h,
        PlatformInput::ModifiersChanged(ModifiersChangedEvent { modifiers, capslock: Default::default() }),
        cx,
    )
}

/// 수정자를 누른 채 `body` 를 실행하고, 결과와 상관없이 **반드시 뗀다** — 안 떼면 창이 Ctrl 이
/// 눌린 줄 알고 다음 클릭까지 그대로 받는다.
async fn with_modifiers<R>(
    h: AnyWindowHandle,
    modifiers: Modifiers,
    cx: &mut AsyncApp,
    body: impl AsyncFnOnce(&mut AsyncApp) -> Result<R, String>,
) -> Result<R, String> {
    let held = modifiers != Modifiers::default();
    if held {
        set_modifiers(h, modifiers, cx)?;
    }
    let result = body(cx).await;
    if held {
        let _ = set_modifiers(h, Modifiers::default(), cx);
    }
    result
}

/// 키 하나를 눌렀다 뗀다. `hold` 가 있으면 그동안 OS 처럼 `is_held` 반복 이벤트를 보낸다.
async fn press_key(
    h: AnyWindowHandle,
    keystroke: Keystroke,
    hold: Option<Duration>,
    cx: &mut AsyncApp,
) -> Result<(), String> {
    let modifiers = keystroke.modifiers;
    with_modifiers(h, modifiers, cx, async |cx| {
        let pressed_at = Instant::now();
        // 키다운 + (바인딩이 안 먹으면) 글자 입력 — GPUI 가 실제 키 입력과 같은 경로로 처리한다.
        // 단 Enter·Tab 같은 제어 문자는 키다운만 — 실제 OS 는 그 글자를 입력칸에 넣지 않는다.
        let control =
            keystroke.clone().with_simulated_ime().key_char.is_some_and(|c| c.chars().all(char::is_control));
        with_window(h, cx, |window, cx| {
            if control {
                window.dispatch_event(
                    PlatformInput::KeyDown(KeyDownEvent {
                        keystroke: keystroke.clone(),
                        is_held: false,
                        prefer_character_input: false,
                    }),
                    cx,
                );
            } else {
                window.dispatch_keystroke(keystroke.clone(), cx);
            }
        })?;
        match hold {
            None => wait_frames(h, 1, cx).await,
            Some(hold) => {
                let repeat = keystroke.clone().with_simulated_ime();
                if hold > KEY_REPEAT_DELAY {
                    // 반복은 누른 시각에서 잰 마감 시각마다 보낸다 — `sleep(간격)` 을 이어 붙이면 타이머
                    // 해상도 때문에 OS 키 반복보다 한참 느려진다.
                    let mut due = pressed_at + KEY_REPEAT_DELAY;
                    while due.duration_since(pressed_at) + KEY_REPEAT_INTERVAL < hold && is_open(h, cx) {
                        sleep(due.saturating_duration_since(Instant::now()), cx).await;
                        dispatch(
                            h,
                            PlatformInput::KeyDown(KeyDownEvent {
                                keystroke: repeat.clone(),
                                is_held: true,
                                prefer_character_input: false,
                            }),
                            cx,
                        )?;
                        due += KEY_REPEAT_INTERVAL;
                    }
                }
                sleep(hold.saturating_sub(pressed_at.elapsed()), cx).await;
            }
        }
        unless_closed(dispatch(h, PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx))
    })
    .await
}

async fn sleep(duration: Duration, cx: &mut AsyncApp) {
    cx.background_executor().timer(duration).await;
}

/// 창이 `frames` 번 새 프레임을 시작할 때까지 기다린다.
async fn wait_frames(h: AnyWindowHandle, frames: usize, cx: &mut AsyncApp) {
    for _ in 0..frames {
        let (tx, rx) = oneshot::channel::<()>();
        let scheduled = with_window(h, cx, |window, _| {
            window.on_next_frame(move |_, _| {
                let _ = tx.send(());
            });
        });
        if scheduled.is_err() {
            return;
        }
        let timeout = cx.background_executor().timer(FRAME_TIMEOUT);
        futures::future::select(rx, Box::pin(timeout)).await;
    }
}

/// 직전 조작이 **화면에 그려질 때까지** 기다린다. `on_next_frame` 콜백은 그 프레임을 그리기
/// **전에** 불리므로, 두 번 기다려야 그 사이의 한 프레임이 온전히 그려진다.
async fn settle(h: AnyWindowHandle, cx: &mut AsyncApp) {
    wait_frames(h, DEFAULT_WAIT_FRAMES, cx).await;
}

/// 입력 텍스트의 글자 하나 → 실제 키보드가 만드는 것과 같은 모양의 키 입력.
fn char_keystroke(ch: char) -> Keystroke {
    let (key, shift) = match ch {
        ' ' => ("space".to_string(), false),
        '\t' => ("tab".to_string(), false),
        c if c.is_ascii_uppercase() => (c.to_ascii_lowercase().to_string(), true),
        c => (c.to_string(), false),
    };
    Keystroke { modifiers: Modifiers { shift, ..Default::default() }, key, key_char: Some(ch.to_string()) }
}

/// 키 표시용 라벨 — GPUI 키 조합 문법 그대로(`ctrl-shift-p`).
fn keystroke_label(keystroke: &Keystroke) -> String {
    keystroke.unparse(HOST_OS)
}

fn typed_label(text: &str) -> String {
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(TYPED_LABEL_MAX_CHARS).collect();
    let more = if chars.next().is_some() { "…" } else { "" };
    format!("“{head}{more}”")
}
