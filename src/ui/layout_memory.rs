//! 칸 너비 기억 — 사이드바 폭, 두 판의 나눔, 선반·미리보기 패널 폭과 열림, 판 목록의 열 폭을 각각 남긴다. 새로 여는 창(새 창·떼어 낸 탭)과 다음
//! 실행의 첫 창이 마지막으로 맞춘 너비·열어 둔 패널로 열린다. 사이드바·패널·열(이름 열 빼고)은 폭(px)을, 창의 나머지를 나눠 갖는
//! 두 판은 몫만 든다 — 판 안에서 남는 폭은 이름 열이 갖는다.
//!
//! 너비·열림은 창마다 따로 든다(사이드바·작업대 뷰) — 한 창에서 바꿔도 다른 창은 그대로다. 끌기를 마치거나 패널을 여닫을 때 그 값을 여기 적고 바로
//! 파일에 쓴다(끌기를 마치는 일은 드물어 미뤄 모을 것이 없다 — 창 배치는 끄는 동안 계속 바뀌어 [`crate::app::window_memory`] 가
//! 멎기를 기다린다). 파일은 창 배치와 따로 둔다 — 망가져도 기본 너비로 열면 그만이다.

use super::sidebar::SIDEBAR_W;
use crate::data_dir;
use gpui::{App, AppContext as _, Global};
use serde::{Deserialize, Serialize};

const FILE_NAME: &str = "layout.json";

/// 남기는 너비(논리 px — 판 나눔만 왼쪽 판의 몫 0‥1)와 패널 열림. 읽을 때 모자라거나 이상한 값은 쓰는 쪽이 제 범위로 맞춘다.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Layout {
    pub sidebar: f32,
    pub split: f32,
    pub shelf: f32,
    pub preview: f32,
    pub shelf_open: bool,
    pub preview_open: bool,
    /// 판 목록 열 폭 — 판마다.
    pub left_columns: ColumnWidths,
    pub right_columns: ColumnWidths,
}

/// 판 목록에서 폭을 든 열(px). 이름 열은 남는 폭을 갖는다.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ColumnWidths {
    pub modified: f32,
    pub kind: f32,
    pub size: f32,
}

impl Default for ColumnWidths {
    fn default() -> Self {
        // 판이 반쪽(기본 창에서 ~470)일 때 이름 열이 130 남짓 남게 — 날짜(`2026-11-28 14:02`)는 다 보인다.
        Self { modified: 120.0, kind: 100.0, size: 64.0 }
    }
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            sidebar: SIDEBAR_W,
            split: super::resize::EVEN_SPLIT,
            shelf: 240.0,
            preview: 280.0,
            shelf_open: false,
            preview_open: false,
            left_columns: ColumnWidths::default(),
            right_columns: ColumnWidths::default(),
        }
    }
}

struct LayoutMemory(Layout);

impl Global for LayoutMemory {}

/// 파일에서 읽어 둔다 — 첫 창보다 먼저.
pub fn init(cx: &mut App) {
    cx.set_global(LayoutMemory(data_dir::read_json(FILE_NAME).unwrap_or_default()));
}

/// 마지막으로 맞춘 너비 — 새 뷰가 시작할 때 읽는다.
pub fn layout(cx: &App) -> Layout {
    cx.try_global::<LayoutMemory>().map(|memory| memory.0).unwrap_or_default()
}

/// 끌기를 마쳤거나 패널을 여닫았다 — 바뀐 값을 적고 백그라운드에서 파일에 쓴다. 그대로면 아무것도 하지 않는다.
pub fn remember(cx: &mut App, change: impl FnOnce(&mut Layout)) {
    let mut layout = layout(cx);
    change(&mut layout);
    if cx.try_global::<LayoutMemory>().is_some_and(|memory| memory.0 == layout) {
        return;
    }
    cx.set_global(LayoutMemory(layout));
    cx.background_spawn(async move {
        if let Err(error) = data_dir::write_json(FILE_NAME, &layout) {
            eprintln!("칸 너비를 저장하지 못했다: {error}");
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_fields_take_their_defaults() {
        let layout: Layout = serde_json::from_str(r#"{ "sidebar": 300.0 }"#).unwrap();
        assert_eq!(layout, Layout { sidebar: 300.0, ..Layout::default() });
    }
}
