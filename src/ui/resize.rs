//! 끌어서 크기 바꾸기 — 순수 계산(규칙 7). 손잡이와 끄는 동안의 리스너는 [`super::sash`].

/// 끄는 중인 크기 조절 하나 — 누른 자리(창 x, 논리 px)와 그때의 값. 값은 누른 뒤 커서가 움직인 만큼만 바뀐다 — 손잡이의 어디를
/// 잡든 경계가 커서 쪽으로 튀지 않는다.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resize {
    press_x: f32,
    start: f32,
}

impl Resize {
    pub fn new(press_x: f32, start: f32) -> Self {
        Self { press_x, start }
    }

    /// 누를 때의 값.
    pub fn start(self) -> f32 {
        self.start
    }

    /// 누른 뒤 커서가 오른쪽으로 움직인 거리.
    pub fn moved(self, x: f32) -> f32 {
        x - self.press_x
    }

    /// 오른쪽으로 끌면 커지는 값 — 왼쪽에 붙은 칸(사이드바).
    pub fn grow_right(self, x: f32) -> f32 {
        self.start + self.moved(x)
    }

    /// 왼쪽으로 끌면 커지는 값 — 오른쪽에 붙은 칸(선반·미리보기).
    pub fn grow_left(self, x: f32) -> f32 {
        self.start - self.moved(x)
    }
}

/// `value` 를 `min`‥`max` 안으로. `max < min` 이면(자리가 모자라면) `min` 이 이긴다 — `f32::clamp` 와 달리 패닉하지 않는다.
pub fn fit(value: f32, min: f32, max: f32) -> f32 {
    value.min(max).max(min)
}

/// 두 판이 같은 폭인 나눔.
pub const EVEN_SPLIT: f32 = 0.5;

/// 두 판 나눔 — 두 판을 합친 폭 `total` 에서 왼쪽 판 폭이 `left` 일 때 왼쪽 판의 몫(0‥1).
///
/// 가운데(두 판이 같은 폭)에서 `detent` 안이면 정확히 [`EVEN_SPLIT`] 에 멈춘다 — 커서가 그만큼 더 가야 떨어진다. 손으로는 1px 도
/// 어긋나지 않게 맞추기 어려운 가운데를 잡게 해 준다. 판마다 `min` 폭은 남기고, 둘 다 남길 자리가 없으면 가운데.
pub fn split(left: f32, total: f32, min: f32, detent: f32) -> f32 {
    if total <= min * 2.0 {
        return EVEN_SPLIT;
    }
    let center = total * EVEN_SPLIT;
    if (left - center).abs() <= detent {
        return EVEN_SPLIT;
    }
    fit(left, min, total - min) / total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resize_follows_the_cursor_from_where_it_was_pressed() {
        let resize = Resize::new(100.0, 240.0);
        assert_eq!(resize.grow_right(130.0), 270.0);
        assert_eq!(resize.grow_left(130.0), 210.0, "오른쪽 칸은 오른쪽으로 끌면 줄어든다");
        assert_eq!(resize.grow_right(100.0), resize.start());
        assert_eq!(resize.moved(90.0), -10.0);
    }

    #[test]
    fn fit_keeps_min_when_there_is_no_room() {
        assert_eq!(fit(50.0, 100.0, 300.0), 100.0);
        assert_eq!(fit(500.0, 100.0, 300.0), 300.0);
        assert_eq!(fit(200.0, 100.0, 80.0), 100.0);
    }

    #[test]
    fn split_stops_at_the_center_within_the_detent() {
        assert_eq!(split(500.0, 1000.0, 100.0, 12.0), EVEN_SPLIT);
        assert_eq!(split(511.0, 1000.0, 100.0, 12.0), EVEN_SPLIT);
        assert_eq!(split(488.0, 1000.0, 100.0, 12.0), EVEN_SPLIT);
        // 멈춤 자리를 넘으면 커서를 그대로 따른다(멈춘 만큼 밀리지 않는다).
        assert_eq!(split(513.0, 1000.0, 100.0, 12.0), 0.513);
        assert_eq!(split(300.0, 1000.0, 100.0, 12.0), 0.3);
    }

    #[test]
    fn split_keeps_each_pane_at_least_min() {
        assert_eq!(split(20.0, 1000.0, 100.0, 12.0), 0.1);
        assert_eq!(split(990.0, 1000.0, 100.0, 12.0), 0.9);
        assert_eq!(split(300.0, 150.0, 100.0, 12.0), EVEN_SPLIT, "두 판을 다 남길 자리가 없으면 가운데");
    }
}
