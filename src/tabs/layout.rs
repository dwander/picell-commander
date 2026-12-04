//! 탭줄 배치 계산 — 순수 함수(창·렌더 없음, 규칙 7).
//!
//! 좌표는 두 가지다.
//! - **창 좌표**: 창 내용 왼쪽 위가 원점(논리 px).
//! - **줄 좌표**: 탭줄 왼쪽 끝([`StripGeometry::left`])이 원점. 탭 `i` 의 몸통은 `i × 폭` 에서 시작한다.
//!
//! 탭 몸통끼리는 틈 없이 붙고, 아래 모서리의 헤일로(퍼짐)만 이웃 탭 쪽으로 [`super::shape::FLARE`] 만큼
//! 넘어간다 — 크롬 탭처럼 이웃끼리 헤일로가 겹친다.

use crate::ui::chrome;

/// 탭 몸통 위 끝(창 좌표 y) — 몸통 아래 끝은 타이틀바 아래 끝이다.
pub const TAB_TOP: f32 = 7.0;
/// 탭 몸통 높이.
pub const TAB_H: f32 = chrome::TITLE_BAR_H - TAB_TOP;
/// 탭 폭 상한.
pub const TAB_MAX_W: f32 = 232.0;
/// 탭 폭 바닥 — 탭이 많으면 크롬처럼 모두 고르게 줄어들되 이 아래로는 줄지 않는다(아이콘 하나, 고른 탭은
/// 닫기 단추 하나가 들어갈 폭). 그래도 넘치는 탭은 탭줄 끝에서 잘린다 — [+] 단추와 창 끌기 자리는 늘 남는다.
pub const TAB_FLOOR_W: f32 = 32.0;
/// 이 폭보다 좁은 탭은 이름을 감추고 아이콘(고른 탭은 닫기 단추)만 가운데 둔다 — 크롬과 같다.
pub const TAB_COMPACT_W: f32 = 64.0;
/// [+] 새 탭 단추가 마지막 탭 뒤에 차지하는 자리(간격 포함).
pub const NEW_TAB_SLOT_W: f32 = 40.0;
/// 마지막 탭 몸통 끝에서 [+] 단추까지 간격 — 헤일로가 단추에 닿지 않게 퍼짐 폭보다 넓다.
pub const NEW_TAB_GAP: f32 = 10.0;
/// [+] 단추 한 변.
pub const NEW_TAB_SIZE: f32 = 28.0;

// [+] 단추는 자기 자리 안에 들고, 마지막 탭의 헤일로가 단추에 닿지 않아야 한다.
const _: () = assert!(NEW_TAB_GAP + NEW_TAB_SIZE <= NEW_TAB_SLOT_W);
const _: () = assert!(NEW_TAB_GAP > super::shape::FLARE);

/// 끄는 탭을 이 탭줄에 **붙일** 때 커서가 들어와야 하는 띠의 여유(px) — 타이틀바 위아래로.
const ATTACH_SLOP_Y: f32 = 6.0;
/// 이미 붙어 있는 탭이 **떨어지기** 전까지 버티는 여유(px). 붙이는 띠보다 넓어야 경계에서 떨지 않는다.
const DETACH_SLOP_Y: f32 = 30.0;
const DETACH_SLOP_X: f32 = 48.0;

/// 한 창의 탭줄 자리. 창 내용 폭과 전체화면 여부만 알면 정해진다 — 그 창을 그리지 않고도 계산할 수 있다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripGeometry {
    /// 탭줄 왼쪽 끝(창 좌표 x) — 첫 탭 몸통이 여기서 시작한다.
    pub left: f32,
    /// 탭줄 오른쪽 끝(창 좌표 x) — [+] 단추까지 이 안에 든다.
    pub right: f32,
}

impl StripGeometry {
    /// 창 내용 폭과 전체화면 여부로 탭줄 자리를 정한다. 떠 있는 창의 자리는 [`super::strip_geometry`] 로 잰다.
    pub fn for_window(window_width: f32, fullscreen: bool) -> Self {
        // 첫 탭의 왼쪽 헤일로가 사이드바 토글 칸을 침범하지 않게 퍼짐 폭만큼 띄운다.
        let left = chrome::leading_inset(fullscreen) + chrome::SIDEBAR_TOGGLE_SLOT_W + super::shape::FLARE;
        let right = window_width - chrome::WINDOW_CONTROLS_W - chrome::DRAG_RESERVE_W;
        Self { left, right: right.max(left) }
    }

    /// 탭줄 폭(줄 좌표 길이).
    pub fn width(&self) -> f32 {
        self.right - self.left
    }

    /// 탭들이 나눠 가질 폭(줄 좌표 길이) — [+] 단추 자리를 뺀 나머지. 이 밖으로 나간 탭은 잘린다.
    pub fn tabs_width(&self) -> f32 {
        (self.width() - NEW_TAB_SLOT_W).max(0.0)
    }

    /// 탭 `count` 개가 나눠 가질 탭 폭.
    pub fn tab_width(&self, count: usize) -> f32 {
        (self.tabs_width() / count.max(1) as f32).clamp(TAB_FLOOR_W, TAB_MAX_W)
    }

    /// 칸 `slot` 의 탭 몸통 왼쪽 끝(줄 좌표).
    pub fn slot_x(slot: usize, tab_width: f32) -> f32 {
        slot as f32 * tab_width
    }

    /// [+] 단추 왼쪽 끝(줄 좌표) — 탭 `count` 개 뒤. 탭이 넘쳐 잘리면 탭줄 끝에 붙어 늘 보인다.
    pub fn new_tab_x(&self, count: usize, tab_width: f32) -> f32 {
        Self::slot_x(count, tab_width).min(self.tabs_width()) + NEW_TAB_GAP
    }

    /// 끄는 탭의 몸통 왼쪽 끝(줄 좌표)을 탭줄 안으로 묶는다 — 다른 탭 `others` 개 사이 어디든.
    pub fn clamp_drag_left(drag_left: f32, tab_width: f32, others: usize) -> f32 {
        drag_left.clamp(0.0, Self::slot_x(others, tab_width))
    }

    /// 끄는 탭이 들어갈 칸 — 몸통 가운데가 넘어선 칸. 0 ..= `others`.
    pub fn insertion_slot(drag_left: f32, tab_width: f32, others: usize) -> usize {
        let center = drag_left + tab_width / 2.0;
        let slot = (center / tab_width).floor().max(0.0) as usize;
        slot.min(others)
    }

    /// 커서(창 좌표)가 이 탭줄에 탭을 **붙일** 띠 안인가.
    pub fn attach_band_contains(&self, x: f32, y: f32) -> bool {
        let x_in = (self.left - super::shape::FLARE..=self.right).contains(&x);
        let y_in = (-ATTACH_SLOP_Y..=chrome::TITLE_BAR_H + ATTACH_SLOP_Y).contains(&y);
        x_in && y_in
    }

    /// 이미 붙은 탭이 아직 **떨어지지 않을** 띠 안인가 — 붙이는 띠보다 넓다.
    pub fn detach_band_contains(&self, x: f32, y: f32) -> bool {
        let x_in = (self.left - DETACH_SLOP_X..=self.right + DETACH_SLOP_X).contains(&x);
        let y_in = (-DETACH_SLOP_Y..=chrome::TITLE_BAR_H + DETACH_SLOP_Y).contains(&y);
        x_in && y_in
    }
}

/// 다른 탭들을 칸에 앉힌다 — 끄는 탭이 `insert` 칸에 끼어 있으면 그 뒤 탭들은 한 칸씩 밀린다.
/// 돌려주는 값은 `others[i]` 가 앉을 칸 번호.
pub fn slots_with_insert(others: usize, insert: Option<usize>) -> Vec<usize> {
    Vec::from_fn(others, |i| match insert {
        Some(at) if i >= at => i + 1,
        _ => i,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide() -> StripGeometry {
        StripGeometry { left: 100.0, right: 1100.0 }
    }

    #[test]
    fn tab_width_is_capped_and_shrinks_evenly() {
        let g = wide();
        assert_eq!(g.tab_width(1), TAB_MAX_W);
        let many = g.tab_width(10);
        assert!((many - (1000.0 - NEW_TAB_SLOT_W) / 10.0).abs() < f32::EPSILON);
        // 크롬처럼 계속 고르게 줄어 탭줄 안에 든다.
        let crowded = g.tab_width(25);
        assert!(crowded < TAB_COMPACT_W && 25.0 * crowded <= g.tabs_width() + 0.01);
        assert_eq!(g.tab_width(1000), TAB_FLOOR_W);
    }

    #[test]
    fn new_tab_button_stays_inside_strip() {
        let g = wide();
        assert_eq!(g.new_tab_x(2, 100.0), 200.0 + NEW_TAB_GAP);
        // 바닥 폭에서도 넘치면 [+] 는 탭줄 끝에 붙는다.
        let x = g.new_tab_x(1000, TAB_FLOOR_W);
        assert!(x + NEW_TAB_SIZE <= g.width());
    }

    #[test]
    fn insertion_slot_follows_tab_center() {
        let w = 100.0;
        assert_eq!(StripGeometry::insertion_slot(0.0, w, 3), 0);
        assert_eq!(StripGeometry::insertion_slot(49.0, w, 3), 0);
        assert_eq!(StripGeometry::insertion_slot(51.0, w, 3), 1);
        assert_eq!(StripGeometry::insertion_slot(250.0, w, 3), 3);
        // 끝을 넘어도 마지막 칸 뒤까지만.
        assert_eq!(StripGeometry::insertion_slot(900.0, w, 3), 3);
        assert_eq!(StripGeometry::insertion_slot(-80.0, w, 3), 0);
    }

    #[test]
    fn drag_left_stays_inside_strip() {
        assert_eq!(StripGeometry::clamp_drag_left(-30.0, 100.0, 2), 0.0);
        assert_eq!(StripGeometry::clamp_drag_left(500.0, 100.0, 2), 200.0);
        assert_eq!(StripGeometry::clamp_drag_left(120.0, 100.0, 2), 120.0);
    }

    #[test]
    fn detach_band_is_wider_than_attach_band() {
        let g = wide();
        let below = crate::ui::chrome::TITLE_BAR_H + 20.0;
        assert!(!g.attach_band_contains(500.0, below));
        assert!(g.detach_band_contains(500.0, below));
        assert!(g.attach_band_contains(500.0, 10.0));
        assert!(!g.detach_band_contains(1300.0, 10.0));
    }

    #[test]
    fn slots_shift_after_insert() {
        assert_eq!(slots_with_insert(3, None), vec![0, 1, 2]);
        assert_eq!(slots_with_insert(3, Some(1)), vec![0, 2, 3]);
        assert_eq!(slots_with_insert(3, Some(3)), vec![0, 1, 2]);
    }
}
