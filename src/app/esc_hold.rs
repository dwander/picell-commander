//! Esc **길게 누르기** — 창을 한 칸씩 줄이는 사다리 (전체화면 → 최대화 → 일반 창).
//! (picell-gpui `ui::esc_hold` 에서 가져왔다. 거기 있는 마지막 칸 "창 닫기" 는 뺐다 — 탭을 든 창이라 잃을 것이 있다.)
//!
//! 짧은 탭은 평소 Esc(끄는 탭 되돌리기)가 그대로 받고, 판정 시간([`HOLD`]) 동안 누르고 있을 때만 한 칸 내려온다.
//! 실수로 나오지 않는 의도적 제스처라 오탐이 없고, "Esc 를 붙들면 창이 작아진다" 는 규칙 하나로 두 칸이 설명된다.
//!
//! ⚠ 판정은 **키 반복(`is_held`)이 아니라 지연 태스크**로 한다 — macOS 에서 Esc 는 IME 를 거쳐 매번 `is_held: false` 로
//! 합성되므로(gpui_macos) 반복 이벤트를 기다리면 영영 발동하지 않는다. 키다운에 태스크를 걸고 키업에 버린다(drop = 취소).

use gpui::{Context, Task, Window};
use std::time::Duration;

/// 판정 시간 — 짧은 탭과 구분한다.
const HOLD: Duration = Duration::from_millis(800);

/// 사다리의 한 칸.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rung {
    LeaveFullscreen,
    Unmaximize,
}

impl Rung {
    /// 이 창이 지금 내려갈 칸 — 일반 창이면 없다.
    fn of(window: &Window) -> Option<Self> {
        if window.is_fullscreen() {
            Some(Self::LeaveFullscreen)
        } else if window.is_maximized() {
            Some(Self::Unmaximize)
        } else {
            None
        }
    }

    fn step_down(self, window: &Window) {
        match self {
            Self::LeaveFullscreen => window.toggle_fullscreen(),
            // 토글이라 최대화를 푼다(Windows 는 gpui-fast 포크 패치).
            Self::Unmaximize => window.zoom_window(),
        }
    }
}

/// 판정 상태 — 창 루트 뷰가 하나씩 든다.
#[derive(Default)]
pub struct EscHold {
    /// Esc 를 누르고 있다 — 손을 뗄 때까지 다시 판정하지 않는다. 한 번 누르면 한 칸만 내려온다.
    held: bool,
    /// 판정 태스크 — 버리면 취소된다.
    task: Option<Task<()>>,
}

impl EscHold {
    /// Esc 키다운 — 내려갈 칸이 있으면 판정을 건다. 키 반복으로 다시 와도 새로 걸지 않는다.
    ///
    /// 어느 칸인지는 **누른 시점**에 정하고 발동할 때 한 번 더 확인한다 — 누르고 있는 사이에 창 상태가 바뀌면(신호등·F11)
    /// 겨눈 적 없는 칸을 내려오게 되기 때문이다.
    pub fn press<T: 'static>(&mut self, window: &mut Window, cx: &mut Context<T>) {
        if std::mem::replace(&mut self.held, true) {
            return;
        }
        let Some(rung) = Rung::of(window) else {
            return;
        };
        self.task = Some(cx.spawn_in(window, async move |_, cx| {
            cx.background_executor().timer(HOLD).await;
            let _ = cx.update(|window, _| {
                if Rung::of(window) == Some(rung) {
                    rung.step_down(window);
                }
            });
        }));
    }

    /// 이번 누름은 다른 처리(끄는 탭 되돌리기)가 가져갔다 — 손을 뗄 때까지 판정을 걸지 않는다. 안 그러면 키 반복으로 다시 오는
    /// 키다운이 판정을 걸어, 끌기를 되돌리려고 누른 Esc 가 창까지 줄인다.
    pub fn swallow(&mut self) {
        *self = Self { held: true, task: None };
    }

    /// 손을 뗐거나 창이 키 입력을 잃었다 — 판정을 취소한다.
    pub fn release(&mut self) {
        *self = Self::default();
    }
}
