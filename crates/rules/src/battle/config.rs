//! 전투 설정: 기본값은 `constants.rs`, 테스트·밸런스 검증은 필드를 바꿔 쓴다.

use super::constants::{
    ATTACK_INTERVAL_TICKS, BASE_HIT_CHANCE, FIREBALL_RANGE, FLEE_SPEED_FACTOR, FLEE_ZONE_WIDTH,
    MAP_HEIGHT, MAP_WIDTH, MAX_TICKS, MELEE_RANGE, MOVE_SPEED, SPAWN_MARGIN, TAMING_RANGE,
    TICKS_PER_SECOND,
};

/// 전투 한 판의 수치 묶음.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BattleConfig {
    pub map_width: f64,
    pub map_height: f64,
    pub ticks_per_second: u32,
    pub max_ticks: u32,
    pub move_speed: f64,
    pub melee_range: f64,
    pub flee_zone_width: f64,
    pub spawn_margin: f64,
    pub attack_interval_ticks: u32,
    pub base_hit_chance: f64,
    pub taming_range: f64,
    pub fireball_range: f64,
    /// 도주 중 이동 속도 배율.
    pub flee_speed_factor: f64,
}

impl BattleConfig {
    /// 틱 한 번에 이동하는 거리.
    pub fn step_distance(&self) -> f64 {
        self.move_speed / f64::from(self.ticks_per_second)
    }

    /// 도주 중 틱 한 번에 이동하는 거리.
    pub fn flee_step_distance(&self) -> f64 {
        self.step_distance() * self.flee_speed_factor
    }
}

impl Default for BattleConfig {
    fn default() -> BattleConfig {
        BattleConfig {
            map_width: MAP_WIDTH,
            map_height: MAP_HEIGHT,
            ticks_per_second: TICKS_PER_SECOND,
            max_ticks: MAX_TICKS,
            move_speed: MOVE_SPEED,
            melee_range: MELEE_RANGE,
            flee_zone_width: FLEE_ZONE_WIDTH,
            spawn_margin: SPAWN_MARGIN,
            attack_interval_ticks: ATTACK_INTERVAL_TICKS,
            base_hit_chance: BASE_HIT_CHANCE,
            taming_range: TAMING_RANGE,
            fireball_range: FIREBALL_RANGE,
            flee_speed_factor: FLEE_SPEED_FACTOR,
        }
    }
}
