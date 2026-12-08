//! 탭 창 루트 뷰 — 타이틀바(탭줄) · 도구줄 · 사이드바 · 작업대.

use super::commands::{NewWindow, ToggleFullscreen};
use super::esc_hold::EscHold;
use super::{APP_NAME, window_memory};
use crate::tabs::{TabList, TabStrip, drag, hosts};
use crate::ui::GUTTER;
use crate::ui::sidebar::Sidebar;
use crate::ui::title_bar::{TitleDragArmed, title_bar};
use crate::ui::toolbar::Toolbar;
use crate::ui::workbench::Workbench;
use crate::workspace::{WorkspaceId, WorkspaceStore};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, AppContext as _, ClickEvent, Context, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, KeyUpEvent, ParentElement as _, Pixels, Render, Styled as _, Subscription, Window, WindowId, px,
};
use gpui_component::{ActiveTheme as _, h_flex, v_flex};

#[derive(Clone, Copy, PartialEq)]
struct ChromeState {
    width: Pixels,
    maximized: bool,
    fullscreen: bool,
}

impl ChromeState {
    fn of(window: &Window) -> Self {
        Self {
            width: window.viewport_size().width,
            maximized: window.is_maximized(),
            fullscreen: window.is_fullscreen(),
        }
    }
}

pub struct CommanderWindow {
    id: WindowId,
    tabs: Entity<TabList>,
    strip: Entity<TabStrip>,
    /// 도구줄(이동·초점 판 경로·검색), 사이드바(누르면 초점 판이 그리로 간다), 가운데 파일 작업 칸(판·명령 모음·상태줄·오른쪽
    /// 패널) — 보여 줄 작업공간의 판을 그린다. 어느 작업공간인지는 [`Self::sync_shown`] 이 알려 주고, 판이 바뀌면 이 뷰들만
    /// 다시 그려진다(창 루트는 판을 읽지 않는다).
    toolbar: Entity<Toolbar>,
    sidebar: Entity<Sidebar>,
    workbench: Entity<Workbench>,
    /// 본문이 보여 줄 작업공간 — 탭 끌기 미리보기까지 반영한 값([`drag::shown_active`]).
    /// 끌기 상태는 마우스가 움직일 때마다 알리므로, 이 값이 **바뀔 때만** 도구줄·작업대에 알린다.
    shown: Option<WorkspaceId>,
    /// 타이틀바가 보는 창 상태 — 바뀔 때만 다시 그린다.
    chrome: ChromeState,
    sidebar_open: bool,
    focus: FocusHandle,
    title_drag: TitleDragArmed,
    esc_hold: EscHold,
    _subscriptions: Vec<Subscription>,
}

impl CommanderWindow {
    pub fn new(tabs: Entity<TabList>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let strip = cx.new(|cx| TabStrip::new(tabs.clone(), window, cx));
        let drag = drag::entity(cx);
        let subscriptions = vec![
            cx.observe_in(&tabs, window, |this, _, window, cx| {
                this.sync_shown(cx);
                this.sync_title(window, cx);
            }),
            cx.observe(&drag, |this, _, cx| this.sync_shown(cx)),
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    // 겹친 창 중 어느 탭줄이 위인지 — 최근에 활성화된 창이 위다.
                    hosts::touch(window.window_handle().window_id(), cx);
                    // 다음 실행의 첫 창은 마지막으로 쓰던 창의 자리에 열린다.
                    window_memory::record(window, cx);
                } else {
                    // 끌던 중 다른 앱으로 넘어갔다 — OS 가 마우스 캡처를 풀어 이벤트가 끊기므로 끌기를 되돌린다.
                    drag::cancel(window, cx);
                    // 누르고 있던 Esc 의 키업도 이 창에 오지 않는다.
                    this.esc_hold.release();
                }
            }),
            // 포커스를 쥔 요소가 사라지면 키 입력이 창 루트까지 오지 않아 단축키가 죽는다 — 루트로 되돌린다.
            cx.on_focus_lost(window, |this, window, cx| window.focus(&this.focus, cx)),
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
            // 타이틀바가 쓰는 창 상태(폭·전체화면 — 탭줄 자리, 최대화 — 복원 단추 모양)가 바뀔 때만 다시 그린다.
            // 탭 하나뿐인 창을 끌면 창이 마우스 이동마다 옮겨지는데, 그때마다 창 전체를 다시 그리지 않게.
            // 다른 모니터로 옮긴 창은 모니터가 위치 알림보다 늦게 바뀐다 — 그 알림에서도 잰다([`window_memory`]).
            cx.observe_window_display(window, |_, window, cx| window_memory::record(window, cx)),
            cx.observe_window_bounds(window, |this, window, cx| {
                window_memory::record(window, cx);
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
        let panes = shown.and_then(|id| WorkspaceStore::panes(id, cx));
        let toolbar = cx.new(|cx| Toolbar::new(panes.clone(), window, cx));
        let sidebar = cx.new(|cx| Sidebar::new(panes.clone(), cx));
        let workbench = cx.new(|cx| Workbench::new(panes, cx));
        let this = Self {
            id: window.window_handle().window_id(),
            tabs,
            strip,
            toolbar,
            sidebar,
            workbench,
            shown,
            chrome: ChromeState::of(window),
            sidebar_open: true,
            focus,
            title_drag: TitleDragArmed::default(),
            esc_hold: EscHold::default(),
            _subscriptions: subscriptions,
        };
        this.sync_title(window, cx);
        this
    }

    /// 창 제목 — 작업 표시줄·Alt+Tab·Mission Control 에서 창을 가려 볼 수 있게 고른 작업공간 이름을 앞에 둔다.
    /// 끌기 미리보기는 따르지 않는다(놓기 전에는 목록이 안 바뀐다).
    fn sync_title(&self, window: &mut Window, cx: &App) {
        if let Some(active) = self.tabs.read(cx).active() {
            window.set_window_title(&format!("{} - {APP_NAME}", WorkspaceStore::title(active, cx)));
        }
    }

    fn sync_shown(&mut self, cx: &mut Context<Self>) {
        let preview = drag::entity(cx).read(cx).preview(self.id);
        let list = self.tabs.read(cx);
        let shown = drag::shown_active(list.tabs(), list.active(), preview);
        if shown != self.shown {
            self.shown = shown;
            // 창 루트는 작업공간을 그리지 않는다 — 그리는 뷰들에만 알린다.
            let panes = shown.and_then(|id| WorkspaceStore::panes(id, cx));
            self.toolbar.update(cx, |toolbar, cx| toolbar.show(panes.clone(), cx));
            self.sidebar.update(cx, |sidebar, cx| sidebar.show(panes.clone(), cx));
            self.workbench.update(cx, |workbench, cx| workbench.show(panes, cx));
        }
    }

    fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        self.sidebar_open.toggle();
        cx.notify();
    }
}

impl Render for CommanderWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let on_toggle = cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_sidebar(cx));
        let theme = cx.theme();

        v_flex()
            .id("commander-window")
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .track_focus(&self.focus)
            // 끄는 중이면 먼저 걷는다 — 탭 하나짜리 창을 끄는 중에 전체화면이 되면 그 창이 커서를 따라 옮겨진다.
            .on_action(cx.listener(|_, _: &ToggleFullscreen, window, cx| {
                drag::cancel(window, cx);
                window.toggle_fullscreen();
            }))
            .on_action(cx.listener(|_, _: &NewWindow, window, cx| super::open_new_window(window, cx)))
            // Esc — 끄는 탭을 제자리로. 끄는 탭이 없으면 길게 눌러 창을 한 칸 줄인다(전체화면 → 최대화 → 일반 창).
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key != "escape" {
                    return;
                }
                if drag::cancel(window, cx) {
                    this.esc_hold.swallow();
                    cx.stop_propagation();
                } else {
                    this.esc_hold.press(window, cx);
                }
            }))
            .on_key_up(cx.listener(|this, event: &KeyUpEvent, _, _| {
                if event.keystroke.key == "escape" {
                    this.esc_hold.release();
                }
            }))
            .child(title_bar(&self.strip, on_toggle, &self.title_drag, window, cx))
            // 본문 — 둘레와 조각 사이 여백은 여기서 한 번만 준다(`ui::GUTTER`). 조각은 바깥 여백을 갖지 않는다.
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .p(px(GUTTER))
                    .gap(px(GUTTER))
                    .child(self.toolbar.clone())
                    .child(
                        h_flex()
                            .flex_1()
                            .min_h_0()
                            .gap(px(GUTTER))
                            .when(self.sidebar_open, |row| row.child(self.sidebar.clone()))
                            .child(self.workbench.clone()),
                    ),
            )
    }
}
