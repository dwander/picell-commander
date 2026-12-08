//! 검색 막대 — 주소줄 오른쪽. 쉬는 동안은 돋보기 하나 든 작은 칸이고, 돋보기를 누르면 주소줄을 밀며 넓어지고 검색칸에
//! 포커스가 간다. 비운 채 포커스를 잃거나 Esc·✕ 면 접힌다 (프로토타입: 검색어로 목록을 거르지 않는다 — `docs/todo.md`).
//!
//! 넓어지는 동작은 이 뷰 안의 폭 애니메이션이다 — 주소줄은 남는 폭을 받는 칸이라 레이아웃이 저절로 줄인다. 애니메이션
//! 프레임은 이 작은 뷰만 다시 그린다(도구줄·창 루트를 건드리지 않는다). picell-gpui `ui::address_bar::search` 와 같은 길.
//!
//! 검색칸은 접혀 있어도 늘 그린다(폭 0) — 펼치며 포커스를 주는 순간 칸이 트리에 있어야 한다. 없으면 창 루트가 포커스를
//! 되가져간다(`CommanderWindow` 의 `on_focus_lost`).

use super::{FIELD_H, field, field_button};
use crate::assets::AppIcon;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Animation, AnimationExt as _, AppContext as _, ClickEvent, Context, ElementId, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, ease_out_quint, px,
};
use gpui_component::input::{Input, InputEvent, InputState};
use gpui_component::{Icon, Sizable as _};
use std::time::Duration;

/// 접힌 막대 폭 — 돋보기 단추 하나(칸 높이와 같은 정사각형). 검색칸은 폭 0 으로 남아 트리에 있다.
const REST_W: f32 = FIELD_H;
/// 펼친 막대 폭.
const OPEN_W: f32 = 260.0;
/// 넓어지고 좁아지는 시간.
const RESIZE: Duration = Duration::from_millis(220);
/// 돋보기 툴팁이자 검색칸 안내 글.
const SEARCH_LABEL: &str = "이 폴더에서 검색";

pub struct SearchBar {
    input: Entity<InputState>,
    open: bool,
    /// 펼침·접힘을 바꾼 횟수 — 폭 애니메이션을 새로 시작하는 키. 0 이면 아직 한 번도 안 바꿨다(처음 그릴 때 움직이지 않는다).
    turns: u64,
    /// 펼치기 전 포커스 — Esc·✕ 로 접으면 거기로 돌려준다.
    prev_focus: Option<FocusHandle>,
    _subscriptions: Vec<Subscription>,
}

impl SearchBar {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(SEARCH_LABEL));
        let input_sub = cx.subscribe_in(&input, window, |this, _, event: &InputEvent, window, cx| match event {
            // 돋보기가 아닌 길(Tab 등)로 검색칸에 들어와도 펼친다.
            InputEvent::Focus => this.set_open(true, cx),
            // 창 안에서 다른 곳으로 옮겨 갈 때만 접는다 — 다른 앱으로 바꿔 창이 비활성이 되어도 Blur 가 와서, 앱을 바꿀 때마다
            // 막대가 접혔다 펴진다(picell-gpui 맥 확인). 그때는 돌아올 때 다시 본다(아래 창 활성 관찰).
            InputEvent::Blur if window.is_window_active() => this.collapse_if_idle(window, cx),
            _ => {}
        });
        // 창으로 돌아올 때 검색칸이 아닌 곳을 눌러 돌아왔으면(포커스가 검색칸으로 안 돌아옴) 그때 접는다.
        let activation_sub = cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.collapse_if_idle(window, cx);
            }
        });
        Self { input, open: false, turns: 0, prev_focus: None, _subscriptions: vec![input_sub, activation_sub] }
    }

    /// 펼치고 검색칸에 포커스 — 돋보기.
    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.input.read(cx).focus_handle(cx).is_focused(window) {
            self.prev_focus = window.focused(cx);
        }
        self.input.update(cx, |input, cx| input.focus(window, cx));
        self.set_open(true, cx);
    }

    /// 검색어를 비우고 접는다 — Esc·✕. 펼치기 전 포커스로 돌려준다(없으면 놓아 창 루트가 되가져간다).
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| input.set_value("", window, cx));
        self.set_open(false, cx);
        match self.prev_focus.take() {
            Some(prev) => window.focus(&prev, cx),
            None => window.blur(cx),
        }
    }

    /// 검색칸이 비었고 포커스도 없으면 접는다.
    fn collapse_if_idle(&mut self, window: &Window, cx: &mut Context<Self>) {
        let input = self.input.read(cx);
        if input.value().trim().is_empty() && !input.focus_handle(cx).is_focused(window) {
            self.set_open(false, cx);
        }
    }

    fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if self.open != open {
            self.open = open;
            self.turns += 1;
            cx.notify();
        }
    }
}

impl Render for SearchBar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bar = field(cx)
            .id("search-bar")
            .flex_shrink_0()
            // 접힌 동안 검색칸은 폭 0 으로 남는다 — 넘치는 글자가 막대 밖으로 새지 않게 자른다.
            .overflow_hidden()
            // Esc — 검색칸(한 줄 입력칸)이 먹지 않고 올려 보낸다. 창 루트의 Esc(끄는 탭 되돌리기·길게 눌러 창 줄이기)까지 가지 않게 멈춘다.
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.close(window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(
                field_button("search-open", Icon::new(AppIcon::Search).small(), SEARCH_LABEL, cx)
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.open(window, cx))),
            )
            .child(div().flex_1().min_w_0().overflow_hidden().child(Input::new(&self.input).small().appearance(false)))
            .when(self.open, |bar| {
                bar.child(
                    field_button("search-close", Icon::new(AppIcon::X).xsmall(), "검색 닫기", cx)
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.close(window, cx))),
                )
            });
        let (from, to) = if self.open { (REST_W, OPEN_W) } else { (OPEN_W, REST_W) };
        if self.turns == 0 {
            return bar.w(px(to)).into_any_element();
        }
        bar.with_animation(
            ElementId::NamedInteger("search-bar-resize".into(), self.turns),
            Animation::new(RESIZE).with_easing(ease_out_quint()),
            move |bar, t| bar.w(px(from + (to - from) * t)),
        )
        .into_any_element()
    }
}
