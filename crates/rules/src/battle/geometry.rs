//! 전투 맵 기하: 점, 직선 이동, 가장자리 구역. 지형·충돌은 없다.

use super::config::BattleConfig;
use super::constants::RANGE_EPSILON;

/// 전투 맵 위의 점 (단위).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec2 {
    pub x: f64,
    pub y: f64,
}

impl Vec2 {
    pub const fn new(x: f64, y: f64) -> Vec2 {
        Vec2 { x, y }
    }

    pub fn distance(self, other: Vec2) -> f64 {
        (self.x - other.x).hypot(self.y - other.y)
    }

    /// `target` 쪽으로 최대 `max_step` 가고, `target` 에서 `stop_at` 안으로는 들어가지 않는다.
    pub fn step_toward(self, target: Vec2, max_step: f64, stop_at: f64) -> Vec2 {
        let dist = self.distance(target);
        let travel = max_step.min(dist - stop_at).max(0.0);
        if dist <= RANGE_EPSILON || travel <= 0.0 {
            return self;
        }
        let k = travel / dist;
        Vec2::new(
            self.x + (target.x - self.x) * k,
            self.y + (target.y - self.y) * k,
        )
    }

    /// `threat` 에서 멀어지는 쪽으로 `step` 만큼. 겹쳐 있으면 `fallback_dx` 방향(±1)으로 간다.
    pub fn step_away(self, threat: Vec2, step: f64, fallback_dx: f64) -> Vec2 {
        let dist = self.distance(threat);
        if dist <= RANGE_EPSILON {
            return Vec2::new(self.x + fallback_dx * step, self.y);
        }
        let k = step / dist;
        Vec2::new(
            self.x + (self.x - threat.x) * k,
            self.y + (self.y - threat.y) * k,
        )
    }
}

impl BattleConfig {
    /// 점을 맵 안으로 제한한다.
    pub fn clamp_to_map(&self, p: Vec2) -> Vec2 {
        Vec2::new(
            p.x.clamp(0.0, self.map_width),
            p.y.clamp(0.0, self.map_height),
        )
    }

    /// 맵 경계에서 도주 구역 폭 안쪽(경계 포함)인지.
    pub fn in_flee_zone(&self, p: Vec2) -> bool {
        p.x <= self.flee_zone_width
            || p.y <= self.flee_zone_width
            || p.x >= self.map_width - self.flee_zone_width
            || p.y >= self.map_height - self.flee_zone_width
    }
}
