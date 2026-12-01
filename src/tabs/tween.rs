//! 탭이 자리를 옮길 때 미끄러지는 움직임 — 순수 상태(규칙 7). 그리는 쪽이 매 프레임 목표 위치를 넘기면
//! 지금 보일 위치를 돌려준다.

use std::collections::HashMap;
use std::hash::Hash;
use std::time::{Duration, Instant};

/// 한 번 미끄러지는 데 걸리는 시간.
const SLIDE: Duration = Duration::from_millis(160);

#[derive(Clone, Copy, Debug)]
struct Slide {
    from: f32,
    to: f32,
    start: Instant,
}

impl Slide {
    fn at(&self, now: Instant) -> (f32, bool) {
        let t = (now.saturating_duration_since(self.start).as_secs_f32() / SLIDE.as_secs_f32()).min(1.0);
        // 끝으로 갈수록 느려지는 3차 감속.
        let eased = 1.0 - (1.0 - t).powi(3);
        (self.from + (self.to - self.from) * eased, t < 1.0 && self.from != self.to)
    }
}

/// 키마다 하나씩 미끄러짐을 든다.
pub struct SlideSet<K> {
    items: HashMap<K, Slide>,
}

impl<K: Eq + Hash + Copy> Default for SlideSet<K> {
    fn default() -> Self {
        Self { items: HashMap::new() }
    }
}

impl<K: Eq + Hash + Copy> SlideSet<K> {
    /// `key` 의 목표를 `target` 으로 두고 지금 위치와 아직 움직이는 중인지를 돌려준다.
    /// 처음 보는 키는 미끄러지지 않고 그 자리에 바로 선다.
    pub fn place(&mut self, key: K, target: f32, now: Instant) -> (f32, bool) {
        let slide = self.items.entry(key).or_insert(Slide { from: target, to: target, start: now });
        if slide.to != target {
            let (current, _) = slide.at(now);
            *slide = Slide { from: current, to: target, start: now };
        }
        slide.at(now)
    }

    /// `key` 를 미끄러짐 없이 `x` 에 세운다 — 커서를 따라가는 탭.
    pub fn snap(&mut self, key: K, x: f32, now: Instant) {
        self.items.insert(key, Slide { from: x, to: x, start: now });
    }

    /// `keep` 에 없는 키를 버린다 — 닫히거나 다른 창으로 간 탭.
    pub fn retain(&mut self, keep: impl Fn(&K) -> bool) {
        self.items.retain(|k, _| keep(k));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_placement_does_not_animate() {
        let mut set = SlideSet::default();
        let now = Instant::now();
        assert_eq!(set.place(1, 50.0, now), (50.0, false));
    }

    #[test]
    fn retarget_starts_from_current_position() {
        let mut set = SlideSet::default();
        let t0 = Instant::now();
        set.place(1, 0.0, t0);
        let (x, moving) = set.place(1, 100.0, t0);
        assert_eq!(x, 0.0);
        assert!(moving);
        let (x, moving) = set.place(1, 100.0, t0 + SLIDE);
        assert_eq!(x, 100.0);
        assert!(!moving);
        // 반쯤 왔을 때 목표가 바뀌면 그 자리에서 다시 출발한다.
        let mid = t0 + SLIDE / 2;
        set.place(1, 0.0, t0);
        set.place(1, 100.0, t0);
        let (half, _) = set.place(1, 100.0, mid);
        let (restart, _) = set.place(1, 200.0, mid);
        assert_eq!(half, restart);
    }
}
