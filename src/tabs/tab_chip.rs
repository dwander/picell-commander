//! 탭 한 장의 그림 — 탭줄([`super::strip`])과 창 밖을 떠다니는 고스트([`super::ghost`])가 같은 것을 쓴다.
//!
//! 몸통 사각형 안에 아이콘·이름·닫기 단추를 놓는다. 바탕은 탭줄에 붙어 있으면 [`super::shape`] 의 헤일로
//! 경로(몸통 밖으로 넘치므로 부모가 자르지 않아야 한다), 떨어져 떠 있으면([`TabChip::floating`]) 네 모서리가
//! 같게 둥근 사각형이다.
//!
//! 틀 경계의 선들([`FrameEdge`] — 경계선·하이라이트)은 탭줄에 붙은 탭이 자기 몫을 긋는다([`TabChip::frame_edge`]) — 고른
//! 탭은 타이틀바의 곧은 선을 덮고 자기 윤곽을 따라 감싸고, 호버 탭은 바탕이 덮은 자리에 곧은 선을 다시 긋는다(틀 위에
//! 떠 있다).

use super::shape;
use crate::assets::AppIcon;
use crate::ui::frame_edge::FrameEdge;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    App, Bounds, ClickEvent, ElementId, Hsla, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, Pixels, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window, canvas, div, fill, point, px, size,
};
use gpui_component::{ActiveTheme as _, Icon, Sizable as _, h_flex};
use std::rc::Rc;

/// 몸통 안쪽 좌우 여백.
const PAD_LEFT: f32 = 12.0;
const PAD_RIGHT: f32 = 7.0;
/// 아이콘·이름·닫기 사이 간격.
const GAP: f32 = 7.0;
/// 닫기 단추 한 변.
const CLOSE_BOX: f32 = 20.0;
/// 탭 사이 구분선이 몸통 위아래에서 비키는 거리.
const SEPARATOR_INSET_Y: f32 = 9.0;
/// 떠 있는 탭의 외곽선 두께 — 바탕화면 어떤 색 위에서도 윤곽이 읽히게.
const OUTLINE_W: f32 = 1.0;
/// 구분선 진하기 — 탭 글자색을 이만큼만 남긴다. 틀 위에서 보일 듯 말 듯하게.
const SEPARATOR_ALPHA: f32 = 0.28;
/// 이 폭보다 좁은 탭은 고르지 않았으면 닫기 단추를 감춘다 — 이름이 들어갈 자리를 남긴다.
pub const CLOSE_MIN_W: f32 = 96.0;

/// 탭 바탕의 상태.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TabTone {
    /// 틀 위에 글자만.
    Plain,
    /// 마우스가 올라간 고르지 않은 탭.
    Hovered,
    /// 고른 탭 — 아래 도구줄과 같은 면.
    Active,
}

type CloseHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// 탭 한 장. 부모가 몸통 크기를 정한다(`size_full`).
#[derive(IntoElement)]
pub struct TabChip {
    id: ElementId,
    title: SharedString,
    tone: TabTone,
    separator: bool,
    frame_edge: FrameEdge,
    floating: bool,
    compact: bool,
    on_close: Option<CloseHandler>,
}

impl TabChip {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>, tone: TabTone) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            tone,
            separator: false,
            frame_edge: FrameEdge::default(),
            floating: false,
            compact: false,
            on_close: None,
        }
    }

    /// 몸통 왼쪽 끝에 이웃 탭과의 구분선을 긋는다.
    pub fn separator(mut self, show: bool) -> Self {
        self.separator = show;
        self
    }

    /// 틀 경계의 선들 중 이 탭이 그을 몫 — 탭줄에 붙은 탭만. 타이틀바가 긋는 것과 같은 값을 넘긴다.
    pub fn frame_edge(mut self, edge: FrameEdge) -> Self {
        self.frame_edge = edge;
        self
    }

    /// 탭줄에서 떨어져 떠 있는 탭(고스트) — 헤일로 없이 네 모서리를 같게 둥글리고 외곽선을 긋는다.
    /// 이어 붙을 아래 면이 없으니 헤일로가 뜻이 없고, 바탕이 틀이 아니라 윤곽이 따로 필요하다.
    pub fn floating(mut self, floating: bool) -> Self {
        self.floating = floating;
        self
    }

    /// 좁은 탭 — 이름을 감추고 가운데에 하나만 둔다: 닫기 단추가 있으면(고른 탭) 그것, 없으면 아이콘.
    /// 크롬이 탭이 많을 때 하는 것과 같다.
    pub fn compact(mut self, compact: bool) -> Self {
        self.compact = compact;
        self
    }

    /// 닫기 단추를 달고 누르면 `handler` 를 부른다.
    pub fn on_close(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_close = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for TabChip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let edge_lines = self.frame_edge.lines(window, cx);
        let theme = cx.theme();
        let fill_color: Option<Hsla> = match self.tone {
            TabTone::Plain => None,
            TabTone::Hovered => Some(theme.tab),
            TabTone::Active => Some(theme.tab_active),
        };
        let fg = if self.tone == TabTone::Active { theme.tab_active_foreground } else { theme.tab_foreground };
        let separator_color = theme.tab_foreground.opacity(SEPARATOR_ALPHA);
        // 떠 있는 탭의 외곽선은 틀 경계선과 같은 색이다 — 둘 다 틀과 면 사이 경계.
        let outline_color = theme.title_bar_border;
        let close_hover = theme.secondary_hover;
        let (tone, separator, floating) = (self.tone, self.separator, self.floating);

        let backdrop = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, window, _| {
                if floating {
                    let quad = fill(bounds, fill_color.unwrap_or_default())
                        .corner_radii(px(shape::TOP_RADIUS))
                        .border_widths(px(OUTLINE_W))
                        .border_color(outline_color);
                    window.paint_quad(quad);
                } else if let Some(color) = fill_color
                    && let Some(path) = shape::fill_path(bounds)
                {
                    window.paint_path(path, color);
                }
                for line in &edge_lines {
                    match tone {
                        TabTone::Active => {
                            if let Some(path) = shape::stroke_path(bounds, line.offset, line.width) {
                                window.paint_path(path, line.color);
                            }
                        }
                        TabTone::Hovered => {
                            window.paint_quad(fill(shape::base_line(bounds, line.offset, line.width), line.color));
                        }
                        TabTone::Plain => {}
                    }
                }
                if separator {
                    let top = bounds.top() + px(SEPARATOR_INSET_Y);
                    let height = bounds.size.height - px(2.0 * SEPARATOR_INSET_Y);
                    let line = Bounds::new(point(bounds.left(), top), size(px(1.0), height));
                    window.paint_quad(fill(line, separator_color));
                }
            },
        )
        .absolute()
        .size_full();

        let close = self.on_close.map(|handler| {
            div()
                .id(self.id.clone())
                .flex_shrink_0()
                .size(px(CLOSE_BOX))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .hover(move |style| style.bg(close_hover))
                // 닫기 단추 누름이 탭 누름(고르기·끌기)으로 번지지 않게.
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(move |event, window, cx| handler(event, window, cx))
                .child(Icon::new(AppIcon::X).xsmall())
        });

        let row = h_flex().relative().size_full().items_center().text_color(fg);
        let content = if self.compact {
            row.justify_center().map(|row| match close {
                Some(close) => row.child(close),
                None => row.child(Icon::new(AppIcon::Folder).small()),
            })
        } else {
            row.pl(px(PAD_LEFT))
                .pr(px(PAD_RIGHT))
                .gap(px(GAP))
                .child(Icon::new(AppIcon::Folder).small())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .text_sm()
                        .child(self.title),
                )
                .when_some(close, |row, close| row.child(close))
        };
        div().size_full().relative().child(backdrop).child(content)
    }
}
