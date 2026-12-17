//! 전투 맵 기하: 점, 직선 이동, 가장자리 구역. 지형·충돌은 없다.

use super::config::BattleConfig;
use super::constants::RANGE_EPSILON;

/// 전투 맵 위의 점 (단위).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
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

    /// `from` 의 반대쪽으로 `max_step` 간다 (겹치면 제자리).
    pub fn step_away(self, from: Vec2, max_step: f64) -> Vec2 {
        let dist = self.distance(from);
        if dist <= RANGE_EPSILON {
            return self;
        }
        let k = max_step / dist;
        Vec2::new(
            self.x + (self.x - from.x) * k,
            self.y + (self.y - from.y) * k,
        )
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
}

impl BattleConfig {
    /// 점을 맵 안으로 제한한다.
    pub fn clamp_to_map(&self, p: Vec2) -> Vec2 {
        Vec2::new(
            p.x.clamp(0.0, self.map_width),
            p.y.clamp(0.0, self.map_height),
        )
    }

    /// 점에서 가장 가까운 맵 경계 위의 점 (후퇴 방향). 같으면 왼쪽·오른쪽·위·아래 순.
    pub fn nearest_edge_point(&self, p: Vec2) -> Vec2 {
        let candidates = [
            (p.x, Vec2::new(0.0, p.y)),
            (self.map_width - p.x, Vec2::new(self.map_width, p.y)),
            (p.y, Vec2::new(p.x, 0.0)),
            (self.map_height - p.y, Vec2::new(p.x, self.map_height)),
        ];
        candidates
            .into_iter()
            .fold(candidates[0], |best, c| if c.0 < best.0 { c } else { best })
            .1
    }

    /// 맵 경계에서 도주 구역 폭 안쪽(경계 포함)인지.
    pub fn in_flee_zone(&self, p: Vec2) -> bool {
        p.x <= self.flee_zone_width
            || p.y <= self.flee_zone_width
            || p.x >= self.map_width - self.flee_zone_width
            || p.y >= self.map_height - self.flee_zone_width
    }
}
