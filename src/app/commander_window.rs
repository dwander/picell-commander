//! 탭 창 루트 뷰 — 타이틀바(탭줄) · 도구줄 · 사이드바 · 본문.

use crate::tabs::{TabList, TabStrip, drag, hosts};
use crate::ui::content::content;
use crate::ui::sidebar::sidebar;
use crate::ui::title_bar::{TitleDragArmed, title_bar};
use crate::ui::toolbar::toolbar;
use crate::workspace::{WorkspaceId, WorkspaceStore};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AppContext as _, ClickEvent, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement as _, Pixels, Render, Styled as _, Subscription, Window, WindowId,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

#[derive(Clone, Copy, PartialEq)]
struct ChromeState {
    width: Pixels,
    maximized: bool,
}

impl ChromeState {
    fn of(window: &Window) -> Self {
        Self { width: window.viewport_size().width, maximized: window.is_maximized() }
    }
}

pub struct CommanderWindow {
    id: WindowId,
    tabs: Entity<TabList>,
    strip: Entity<TabStrip>,
    /// 본문이 보여 줄 작업공간 — 탭 끌기 미리보기까지 반영한 값([`drag::shown_active`]).
    /// 끌기 상태는 마우스가 움직일 때마다 알리므로, 이 값이 **바뀔 때만** 창을 다시 그린다.
    shown: Option<WorkspaceId>,
    /// 타이틀바가 보는 창 상태 — 바뀔 때만 다시 그린다.
    chrome: ChromeState,
    sidebar_open: bool,
    focus: FocusHandle,
    title_drag: TitleDragArmed,
    _subscriptions: Vec<Subscription>,
}

impl CommanderWindow {
    pub fn new(tabs: Entity<TabList>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let strip = cx.new(|cx| TabStrip::new(tabs.clone(), window, cx));
        let drag = drag::entity(cx);
        let subscriptions = vec![
            cx.observe(&tabs, |this, _, cx| this.sync_shown(cx)),
            cx.observe(&drag, |this, _, cx| this.sync_shown(cx)),
            cx.observe_window_activation(window, |_, window, cx| {
                if window.is_window_active() {
                    // 겹친 창 중 어느 탭줄이 위인지 — 최근에 활성화된 창이 위다.
                    hosts::touch(window.window_handle().window_id(), cx);
                } else {
                    // 끌던 중 다른 앱으로 넘어갔다 — OS 가 마우스 캡처를 풀어 이벤트가 끊기므로 끌기를 되돌린다.
                    drag::cancel(window, cx);
                }
            }),
            // 창이 닫히면 그 창 탭들의 작업공간도 지운다 — 다른 창으로 옮겨 간 탭은 이미 목록에서 빠져 있다.
            cx.on_release(|this, cx| {
                let tabs = this.tabs.read(cx).tabs().to_vec();
                for tab in tabs {
                    WorkspaceStore::remove(tab, cx);
                }
            }),
            cx.observe_window_appearance(window, |_, window, cx| {
                crate::theme::on_system_appearance_changed(window, cx);
            }),
            // 타이틀바가 쓰는 창 상태(폭 — 탭줄 자리, 최대화 — 복원 단추 모양)가 바뀔 때만 다시 그린다.
            // 탭 하나뿐인 창을 끌면 창이 마우스 이동마다 옮겨지는데, 그때마다 창 전체를 다시 그리지 않게.
            cx.observe_window_bounds(window, |this, window, cx| {
                let chrome = ChromeState::of(window);
                if chrome != this.chrome {
                    this.chrome = chrome;
                    cx.notify();
                }
            }),
        ];
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let shown = tabs.read(cx).active();
        Self {
            id: window.window_handle().window_id(),
            tabs,
            strip,
            shown,
            chrome: ChromeState::of(window),
            sidebar_open: true,
            focus,
            title_drag: TitleDragArmed::default(),
            _subscriptions: subscriptions,
        }
    }

    fn sync_shown(&mut self, cx: &mut Context<Self>) {
        let preview = drag::entity(cx).read(cx).preview(self.id);
        let list = self.tabs.read(cx);
        let shown = drag::shown_active(list.tabs(), list.active(), preview);
        if shown != self.shown {
            self.shown = shown;
            cx.notify();
        }
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_open.toggle();
        cx.notify();
    }
}

impl Render for CommanderWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let workspace = self.shown.and_then(|id| WorkspaceStore::get(id, cx).cloned());
        let on_toggle = cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_sidebar(cx));
        let theme = cx.theme();

        v_flex()
            .id("commander-window")
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .track_focus(&self.focus)
            // Esc — 끄는 탭을 제자리로.
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && drag::cancel(window, cx) {
                    cx.stop_propagation();
                }
            }))
            .child(title_bar(&self.strip, on_toggle, &self.title_drag, window, cx))
            .child(toolbar(workspace.as_ref(), cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .when(self.sidebar_open, |row| row.child(sidebar(cx)))
                    .child(content(workspace.as_ref(), cx)),
            )
    }
}
