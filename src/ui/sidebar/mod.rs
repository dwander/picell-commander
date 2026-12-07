//! 사이드바 — 즐겨찾기 폴더, 드라이브(용량·꺼내기), 클라우드 폴더, 리눅스 배포판([`crate::places`]). 타이틀바 왼쪽 토글로 접는다.
//! 항목을 누르면 초점 판이 그리로 간다. 초점 판이 보고 있는 자리의 행이 고른 행이다.
//!
//! 오른쪽 가장자리(본문 여백)를 끌어 폭을 바꾼다 — 창마다 따로, 끌기를 마친 폭은 새 창·다음 실행이 이어받는다
//! ([`super::layout_memory`]).
//!
//! 묶음 제목을 누르면 그 묶음을 접는다(창마다). 묶음이 비면 제목째 숨는다. 목록이 넘치면 오른쪽에 스크롤 막대 자리를 비우고
//! 막대를 세운다 — 넘치지 않으면 그 자리도 없다([`Sidebar::scroll_area`]).
//!
//! 아래 끝에 바닥글 — 설정 단추(목업: 동작 없음)와 테마 토글([`super::theme_switch`]).
//!
//! 목록은 앱 전역([`Places`])이라 모든 창의 사이드바가 같이 바뀐다. 판 상태는 초점 판 위치만 관찰해 바뀔 때만 다시 그린다
//! — 판 항목을 누를 때마다 사이드바까지 다시 그리지 않게([`Sidebar::sync_current`]).

mod eject;
mod row;

use super::GUTTER;
use super::label_button::label_button;
use super::layout_memory;
use super::resize::{self, Resize};
use super::sash::{SASH_W, SashLook, drag_listeners, sash};
use super::theme_switch::theme_switch;
use crate::assets::AppIcon;
use crate::places::{self, Place, Places, Volume};
use crate::workspace::Panes;
use eject::eject_slot;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, Entity, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    ParentElement as _, Pixels, Render, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, canvas, div, px,
};
use gpui_component::scroll::{Scrollbar, ScrollbarMode, ScrollbarThumbStyle};
use gpui_component::tooltip::Tooltip;
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex, v_flex};
use row::{name_label, place_icon, row, volume_body, volume_icon};
use std::collections::BTreeSet;
use std::path::Path;

/// 사이드바 처음 폭(기억이 없을 때) — 항목 폭 그대로다. 둘레 여백은 감싸는 쪽이 준다([`super::GUTTER`]).
pub const SIDEBAR_W: f32 = 204.0;
/// 끌어서 맞출 수 있는 폭 — 좁으면 드라이브 이름·남은 자리가 읽히지 않고, 넓으면 판 자리를 먹는다.
const SIDEBAR_MIN_W: f32 = 160.0;
const SIDEBAR_MAX_W: f32 = 420.0;
/// 묶음 제목의 접기 화살표 — 펼친 묶음은 제목에 마우스를 올렸을 때만 보인다.
const CHEVRON_HIDDEN_OPACITY: f32 = 0.0;
/// 스크롤 막대 자리 폭 — 목록이 넘칠 때만 목록 오른쪽에 비운다.
const SCROLLBAR_LANE: f32 = 10.0;
/// 막대 손잡이 — 쉴 때와 마우스를 올렸을 때(끌 때)의 폭, 자리 안 여백. 둘 다 자리 가운데에 선다.
const THUMB_W: f32 = 4.0;
const THUMB_INSET: f32 = 3.0;
const THUMB_HOVER_W: f32 = 6.0;
const THUMB_HOVER_INSET: f32 = 2.0;

/// 사이드바 묶음.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Section {
    Favorites,
    Drives,
    Cloud,
    Linux,
}

impl Section {
    fn title(self) -> &'static str {
        match self {
            Self::Favorites => "즐겨찾기",
            // 탐색기 "내 PC", Finder "위치".
            Self::Drives => cfg_select! { target_os = "macos" => "위치", _ => "내 PC" },
            Self::Cloud => "클라우드",
            Self::Linux => "리눅스",
        }
    }

    /// 요소 id·호버 묶음 이름 — 묶음마다 달라야 한다(형제 요소 id 가 겹치면 조상까지 다시 빌드된다).
    fn key(self) -> &'static str {
        match self {
            Self::Favorites => "sidebar-favorites",
            Self::Drives => "sidebar-drives",
            Self::Cloud => "sidebar-cloud",
            Self::Linux => "sidebar-linux",
        }
    }
}

pub struct Sidebar {
    /// 보여 줄 작업공간의 두 판 — [`crate::app::CommanderWindow`] 이 알려 준다(도구줄·작업대와 같은 것).
    panes: Option<Entity<Panes>>,
    /// 초점 판의 위치 — 이 자리의 행이 고른 행이다.
    current: Option<SharedString>,
    /// 접은 묶음 — 창마다.
    folded: BTreeSet<Section>,
    /// 폭 — 창마다. 끌기를 마치면 기억한다.
    width: f32,
    /// 가장자리를 끄는 중.
    resizing: Option<Resize>,
    scroll: ScrollHandle,
    /// 목록이 넘치는가 — 막대 자리를 비울지. 배치가 끝나야 알아서 그린 뒤에 잰다([`Self::scroll_area`]).
    overflows: bool,
    _watch_panes: Option<Subscription>,
    _watch_places: Subscription,
}

impl Sidebar {
    pub fn new(panes: Option<Entity<Panes>>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            panes: None,
            current: None,
            folded: BTreeSet::new(),
            width: resize::fit(layout_memory::layout(cx).sidebar, SIDEBAR_MIN_W, SIDEBAR_MAX_W),
            resizing: None,
            scroll: ScrollHandle::default(),
            overflows: false,
            _watch_panes: None,
            _watch_places: cx.observe_global::<Places>(|_, cx| cx.notify()),
        };
        this.show(panes, cx);
        this
    }

    /// 보여 줄 작업공간이 바뀌었다.
    pub fn show(&mut self, panes: Option<Entity<Panes>>, cx: &mut Context<Self>) {
        if panes == self.panes {
            return;
        }
        self._watch_panes = panes.as_ref().map(|panes| cx.observe(panes, |this, _, cx| this.sync_current(cx)));
        self.panes = panes;
        self.sync_current(cx);
    }

    /// 초점 판 위치를 다시 읽는다 — 바뀌었을 때만 다시 그린다.
    fn sync_current(&mut self, cx: &mut Context<Self>) {
        let current = self.panes.as_ref().map(|panes| panes.read(cx).focused_pane().location.clone());
        if current != self.current {
            self.current = current;
            cx.notify();
        }
    }

    /// 항목을 눌렀다 — 초점 판이 그리로 간다.
    fn navigate(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Some(panes) = &self.panes else {
            return;
        };
        let location = SharedString::from(path.to_string_lossy().into_owned());
        panes.update(cx, |panes, cx| {
            if panes.navigate(location) {
                cx.notify();
            }
        });
    }

    /// 가장자리를 눌렀다 — 끄는 동안 창 단위 리스너가 달린다([`drag_listeners`]).
    fn begin_resize(&mut self, x: Pixels, cx: &mut Context<Self>) {
        self.resizing = Some(Resize::new(x.as_f32(), self.width));
        cx.notify();
    }

    fn resize_to(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let Some(resizing) = self.resizing else {
            return;
        };
        let width = resize::fit(resizing.grow_right(x.as_f32()), SIDEBAR_MIN_W, SIDEBAR_MAX_W);
        if width != self.width {
            self.width = width;
            cx.notify();
        }
    }

    /// 끌기를 마쳤다 — 폭을 기억한다.
    fn end_resize(&mut self, cx: &mut Context<Self>) {
        if self.resizing.take().is_some() {
            let width = self.width;
            layout_memory::remember(cx, |layout| layout.sidebar = width);
            cx.notify();
        }
    }

    /// 오른쪽 가장자리 손잡이 — 사이드바와 작업대 사이 여백 가운데에 선다. 끄는 동안 창 단위 리스너를 함께 단다. 둘 다 절대
    /// 위치라 사이드바 칸 사이 여백을 차지하지 않는다(감싸면 그 감싼 칸이 여백 한 칸을 먹는다).
    fn resize_handle(&self, cx: &Context<Self>) -> Vec<AnyElement> {
        let look = if self.resizing.is_some() { SashLook::Dragging } else { SashLook::Idle };
        let this = cx.entity().downgrade();
        let listeners = self.resizing.is_some().then(|| {
            let end = this.clone();
            drag_listeners(
                move |x, _, _, cx| {
                    let _ = this.update(cx, |sidebar, cx| sidebar.resize_to(x, cx));
                },
                move |_, cx| {
                    let _ = end.update(cx, |sidebar, cx| sidebar.end_resize(cx));
                },
            )
        });
        let handle = sash("sidebar-sash", look, cx).left(px(self.width + (GUTTER - SASH_W) / 2.0)).on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, _, cx| {
                this.begin_resize(event.position.x, cx);
                cx.stop_propagation();
            }),
        );
        std::iter::once(handle.into_any_element()).chain(listeners.map(IntoElement::into_any_element)).collect()
    }

    fn toggle_fold(&mut self, section: Section, cx: &mut Context<Self>) {
        if !self.folded.remove(&section) {
            self.folded.insert(section);
        }
        cx.notify();
    }

    fn is_current(&self, path: &Path) -> bool {
        self.current.as_deref().is_some_and(|current| places::same_location(current, &path.to_string_lossy()))
    }

    /// 묶음 하나 — 제목과(접지 않았으면) 행들. 행이 없으면 아무것도 그리지 않는다.
    fn section(&self, section: Section, rows: Vec<AnyElement>, cx: &Context<Self>) -> Option<AnyElement> {
        if rows.is_empty() {
            return None;
        }
        let folded = self.folded.contains(&section);
        let theme = cx.theme();
        let chevron = Icon::new(if folded { AppIcon::ChevronRight } else { AppIcon::ChevronDown }).xsmall();
        let title = h_flex()
            .id(section.key())
            .group(section.key())
            .px_2()
            .pb_1()
            .gap_1()
            .items_center()
            .text_xs()
            .text_color(theme.muted_foreground)
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_fold(section, cx)))
            .child(section.title())
            .child(
                h_flex()
                    .when(!folded, |arrow| {
                        arrow.opacity(CHEVRON_HIDDEN_OPACITY).group_hover(section.key(), |style| style.opacity(1.0))
                    })
                    .child(chevron),
            );
        Some(v_flex().gap_0p5().child(title).when(!folded, |list| list.children(rows)).into_any_element())
    }

    /// 드라이브가 아닌 자리들의 행.
    fn place_rows(&self, section: Section, places: &[Place], cx: &Context<Self>) -> Vec<AnyElement> {
        places
            .iter()
            .enumerate()
            .map(|(i, place)| {
                let path = place.path.clone();
                row((section.key(), i), place_icon(place.kind), self.is_current(&place.path), name_label(place.name.clone()).flex_1(), cx)
                    .on_click(cx.listener(move |this, _, _, cx| this.navigate(&path, cx)))
                    .into_any_element()
            })
            .collect()
    }

    /// 드라이브 행 — 용량을 알면 사용량 막대·남은 자리(툴팁에 전체 크기), 외부 장치면 이름 줄 끝에 꺼내기 단추.
    fn volume_rows(&self, volumes: &[Volume], cx: &Context<Self>) -> Vec<AnyElement> {
        volumes
            .iter()
            .enumerate()
            .map(|(i, volume)| {
                let path = volume.root.clone();
                let eject = volume.kind.is_ejectable().then(|| eject_slot(&volume.root, cx));
                let body = volume_body(volume.name.clone(), volume.space, eject, cx);
                let capacity = volume.space.map(|space| {
                    SharedString::from(format!(
                        "{} 중 {} 남음",
                        places::format_size(space.total),
                        places::format_size(space.free)
                    ))
                });
                row((Section::Drives.key(), i), volume_icon(volume.kind), self.is_current(&volume.root), body, cx)
                    .when_some(capacity, |row, capacity| {
                        row.tooltip(move |window, cx| Tooltip::new(capacity.clone()).build(window, cx))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.navigate(&path, cx)))
                    .into_any_element()
            })
            .collect()
    }

    /// 묶음들을 세로로 스크롤하는 자리. 목록이 넘치면 오른쪽에 막대 자리([`SCROLLBAR_LANE`])를 비우고 그 위에 막대를 세운다 —
    /// 막대가 행 끝(남은 자리·꺼내기 단추)을 덮지 않게. 넘치지 않으면 막대도 자리도 없다(막대는 Kit 이 알아서 숨긴다).
    ///
    /// 넘치는지는 배치가 끝나야 안다 — 목록 뒤의 측정 캔버스가 그리는 중에 재서, 그린 것과 다르면 다음 프레임에 다시 그린다
    /// (그리는 중의 notify 는 버려진다). 창 높이가 바뀌어 넘침이 바뀌어도 같은 길로 따라간다. 행은 줄을 바꾸지 않아 자리를
    /// 비워도 목록 높이가 그대로라 오가지 않는다.
    fn scroll_area(&self, sections: impl IntoIterator<Item = AnyElement>, cx: &Context<Self>) -> impl IntoElement {
        let list = v_flex()
            .id("sidebar-places")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .gap_4()
            .when(self.overflows, |list| list.pr(px(SCROLLBAR_LANE)))
            .children(sections);

        let (scroll, drawn, this) = (self.scroll.clone(), self.overflows, cx.entity().downgrade());
        let measure = canvas(
            move |_, window, _| {
                let overflows = scroll.max_offset().y > Pixels::ZERO;
                if overflows != drawn {
                    window.on_next_frame(move |_, cx| {
                        let _ = this.update(cx, |this, cx| {
                            if this.overflows != overflows {
                                this.overflows = overflows;
                                cx.notify();
                            }
                        });
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_0();

        let scrollbar = Scrollbar::vertical(&self.scroll)
            .id("sidebar-scrollbar")
            .mode(ScrollbarMode::Always)
            .viewport_from_layout()
            .styles(|styles| {
                // 마우스를 올렸을 때와 끌 때는 같은 굵은 손잡이.
                let wide = |thumb: ScrollbarThumbStyle| {
                    thumb.width(px(THUMB_HOVER_W)).inset(px(THUMB_HOVER_INSET)).radius(px(THUMB_HOVER_W / 2.0))
                };
                styles
                    .track(|track| track.width(px(SCROLLBAR_LANE)))
                    .thumb(|thumb| thumb.width(px(THUMB_W)).inset(px(THUMB_INSET)).radius(px(THUMB_W / 2.0)))
                    .thumb_hover(wide)
                    .thumb_active(wide)
            });

        div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(list)
            .child(measure)
            .child(div().absolute().inset_0().child(scrollbar))
    }
}

impl Render for Sidebar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let places = cx.global::<Places>();
        let sections = [
            self.section(Section::Favorites, self.place_rows(Section::Favorites, places.favorites(), cx), cx),
            self.section(Section::Drives, self.volume_rows(places.volumes(), cx), cx),
            self.section(Section::Cloud, self.place_rows(Section::Cloud, places.clouds(), cx), cx),
            self.section(Section::Linux, self.place_rows(Section::Linux, places.linux(), cx), cx),
        ];

        v_flex()
            .relative()
            .w(px(self.width))
            .h_full()
            .flex_shrink_0()
            .gap(px(GUTTER))
            .bg(cx.theme().sidebar)
            .child(self.scroll_area(sections.into_iter().flatten(), cx))
            .child(footer(cx))
            .children(self.resize_handle(cx))
    }
}

/// 바닥글 — 설정 단추와 테마 토글. 위 목록과 선으로 나누지 않는다(나눌 땐 `Divider` — 규칙 22).
fn footer(cx: &App) -> impl IntoElement {
    // 단추 높이는 테마 토글 높이와 같다(둘 다 30).
    let settings = label_button("settings", AppIcon::Settings, "설정", cx)
        .flex_1()
        .min_w_0()
        .text_color(cx.theme().sidebar_foreground);

    h_flex()
        .flex_shrink_0()
        .gap_2()
        .items_center()
        .child(settings)
        .child(theme_switch(cx))
}
