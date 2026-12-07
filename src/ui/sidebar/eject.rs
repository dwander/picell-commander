//! 꺼내기 단추와 그 흐름 — 누르면 백그라운드에서 한 번 꺼내 보고, 막혀 있으면 그렇다고 알린 뒤 기다리며 다시 해 본다
//! ([`crate::places::retry_eject`]). 결과는 누른 창에 알린다(성공이면 목록을 바로 다시 읽는다). picell-gpui
//! `panels/folder_tree/eject.rs` 의 흐름이다.
//!
//! 단추는 드라이브 이름 줄 끝에 바탕 없이 선다 — 사이드바 드라이브 행의 꺼내기는 탐색기·Finder 의 관례적인 자리다(규칙 13 의
//! 예외, 탭 닫기와 같은 결). 꺼내는 동안은 같은 자리에 스피너를 그린다 — 눌렸는지 모르고 다시 누르지 않게.

use crate::assets::AppIcon;
use crate::places::{self, Places};
use gpui::{
    AnyElement, AnyWindowHandle, App, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _, div, px,
};
use gpui_component::notification::{Notification, NotificationType};
use gpui_component::spinner::Spinner;
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, WindowExt as _};
use std::path::{Path, PathBuf};

// 같은 동작을 탐색기는 "꺼내기", Finder 는 "추출" 이라 부른다. 활용형이 문장마다 달라 문구를 통째로 OS 마다 둔다.
/// 단추 툴팁.
const ACTION: &str = cfg_select! { target_os = "macos" => "추출", _ => "꺼내기" };
/// 막혀서 기다리는 동안.
const WAITING: &str = cfg_select! {
    target_os = "macos" => "장치를 추출하는 중… (사용이 끝나기를 기다립니다)",
    _ => "장치를 꺼내는 중… (사용이 끝나기를 기다립니다)",
};
const DONE: &str = cfg_select! {
    target_os = "macos" => "드라이브를 안전하게 추출했습니다",
    _ => "드라이브를 안전하게 제거했습니다",
};
/// 뒤에 ` — {사유}` 가 붙는다.
const FAILED: &str = cfg_select! {
    target_os = "macos" => "드라이브를 추출할 수 없습니다",
    _ => "드라이브를 제거할 수 없습니다",
};

/// 단추 한 변 — 이름 줄 높이(`text_sm` 한 줄) 안에 든다.
const BUTTON_SIZE: f32 = 18.0;
const BUTTON_RADIUS: f32 = 4.0;

/// 드라이브 이름 줄 끝의 꺼내기 단추(꺼내는 중이면 스피너).
pub fn eject_slot(root: &Path, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let slot = div().flex_shrink_0().size(px(BUTTON_SIZE)).flex().items_center().justify_center();
    if cx.global::<Places>().is_ejecting(root) {
        return slot.child(Spinner::new().xsmall().color(theme.muted_foreground)).into_any_element();
    }
    let root = root.to_path_buf();
    // 행의 호버 바탕 위에 서므로 그보다 한 단계 짙은 고름 덧칠로 떠오른다.
    let hover = theme.list_active;
    slot.id("eject")
        .rounded(px(BUTTON_RADIUS))
        .hover(move |style| style.bg(hover))
        .child(Icon::new(AppIcon::Eject).xsmall().text_color(theme.muted_foreground))
        .tooltip(|window, cx| Tooltip::new(ACTION).build(window, cx))
        // 누름부터 끊는다 — 행까지 가면 그 드라이브로 가는 누름이 된다.
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            eject(root.clone(), window.window_handle(), cx);
        })
        .into_any_element()
}

/// 볼륨을 꺼낸다 — 이미 꺼내는 중이면 아무것도 하지 않는다.
fn eject(root: PathBuf, window: AnyWindowHandle, cx: &mut App) {
    if !places::begin_eject(&root, cx) {
        return;
    }
    cx.spawn(async move |cx| {
        // 먼저 한 번만 — 대개 여기서 끝나고, 그때는 "꺼내는 중" 알림이 군더더기다.
        let attempt = root.clone();
        let first = cx.background_executor().spawn(async move { places::try_eject(&attempt) }).await;
        let result = match first {
            // 막혔다 — 십수 초를 조용히 기다리면 눌리기나 한 건지 알 수 없다. 기다린다고 알리고 다시 해 본다.
            Err(error) if error.retryable => {
                cx.update(|cx| notify(window, WAITING.to_string(), NotificationType::Info, cx));
                places::retry_eject(root.clone(), cx.background_executor().clone()).await
            }
            other => other,
        };
        cx.update(|cx| {
            places::end_eject(&root, cx);
            match result {
                Ok(()) => {
                    notify(window, DONE.to_string(), NotificationType::Success, cx);
                    // 드라이브가 빠졌다 — 다음 읽기를 기다리지 않는다.
                    places::refresh(cx);
                }
                // 사유를 그대로 — 무엇이 막는지 알아야 사용자가 손을 쓴다.
                Err(error) => notify(window, format!("{FAILED} — {}", error.reason), NotificationType::Error, cx),
            }
        });
    })
    .detach();
}

/// 꺼내기를 누른 창에 알린다. 그새 창이 닫혔으면 알릴 곳이 없다 — 꺼내기 자체는 끝났다.
fn notify(window: AnyWindowHandle, message: String, kind: NotificationType, cx: &mut App) {
    let note = Notification::new().message(message).with_type(kind);
    let _ = window.update(cx, |_, window, cx| window.push_notification(note, cx));
}
