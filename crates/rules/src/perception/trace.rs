//! 흔적(sign 단계) 발견: 이동 수단에 따른 발견 확률과 시드 고정 판정 (D-005, D-010·D-011).
//! 걷기는 배율 1.0 이라 반경 안의 흔적을 늘 본다. 달리면 판정 주기(10분) 구간마다 개체별로 한 번
//! 굴려 배율 확률로만 본다. 같은 구간 안에서는 몇 번을 물어도 같은 답이다.

use living_world_domain::roamer::RoamerId;
use living_world_domain::time::{GameTime, SECONDS_PER_MINUTE};

use super::constants::{ROAMER_SEED_MIX, RUN_TRACE_DISCOVERY_FACTOR, TREND_WINDOW_MINUTES};
use crate::movement::MovementMode;
use crate::random::{RandomSource, SeededRandom};

/// 구간 번호를 시드에 섞는 상수.
const WINDOW_SEED_MIX: u64 = 0xD6E8_FEB8_6659_FD93;

/// `mode` 로 움직이는 동안의 흔적 발견 확률 배율. 걷기 1.0, 달리기 `RUN_TRACE_DISCOVERY_FACTOR`.
pub fn trace_discovery_factor(mode: MovementMode) -> f64 {
    match mode {
        MovementMode::Walk => 1.0,
        MovementMode::Run => RUN_TRACE_DISCOVERY_FACTOR,
    }
}

/// 배율 `factor` 로 개체 `roamer` 의 흔적을 `now` 에 발견하는가. 확률은 `factor` 이고 같은 시드·개체·
/// 판정 구간이면 같은 결과다. `factor >= 1` 이면 늘 발견, `<= 0` 이면 결코 못 본다.
pub fn trace_discovered(world_seed: u64, roamer: RoamerId, now: GameTime, factor: f64) -> bool {
    if factor >= 1.0 {
        return true;
    }
    let window = now.0 / (TREND_WINDOW_MINUTES * SECONDS_PER_MINUTE);
    let seed = world_seed
        ^ u64::from(roamer.0).wrapping_mul(ROAMER_SEED_MIX)
        ^ window.wrapping_mul(WINDOW_SEED_MIX);
    SeededRandom::new(seed).next_unit() < factor
}

#[cfg(test)]
mod tests {
    use std::slice::from_ref;

    use living_world_domain::map::{MapPoint, Terrain};
    use living_world_domain::roamer::{RoamerKind, Tier};
    use living_world_domain::world::static_world;

    use super::*;
    use crate::perception::{Viewpoint, effective_radius_km, perceive_with, roamer_point};

    const SEED: u64 = 0x4C57_0043;

    #[test]
    fn walking_always_sees_traces_and_running_uses_the_constant() {
        assert_eq!(trace_discovery_factor(MovementMode::Walk), 1.0);
        assert_eq!(
            trace_discovery_factor(MovementMode::Run),
            RUN_TRACE_DISCOVERY_FACTOR
        );
        assert!(trace_discovered(SEED, RoamerId(1), GameTime(0), 1.0));
        assert!(!trace_discovered(SEED, RoamerId(1), GameTime(0), 0.0));
    }

    #[test]
    fn a_roll_is_stable_within_a_window_and_deterministic() {
        let start = GameTime(6_000);
        let first = trace_discovered(SEED, RoamerId(3), start, 0.5);
        for offset in [0, 1, 599] {
            let now = GameTime(start.0 + offset);
            assert_eq!(trace_discovered(SEED, RoamerId(3), now, 0.5), first);
        }
    }

    /// 같은 시드·같은 지점에서 달리기는 흔적을 걷기보다 덜 발견한다.
    #[test]
    fn running_discovers_fewer_traces_than_walking_over_the_same_seed() {
        let world = static_world().unwrap();
        let monster = world
            .roamers
            .iter()
            .find(|r| r.kind == RoamerKind::MonsterGroup)
            .unwrap();
        let only = from_ref(monster);
        let (mut walk_seen, mut run_seen, windows) = (0, 0, 1_000);
        for window in 0..windows {
            let now = GameTime(world.start_time.0 + window * 600);
            let at = roamer_point(&world.map, monster, SEED, now).unwrap();
            // 흔적 단계: 유효 반경의 1.2 배 떨어진 곳에서 본다.
            let distance = effective_radius_km(Terrain::Plain, now) * 1.2;
            let point = MapPoint {
                x: at.x + distance,
                y: at.y,
            };
            let viewpoint = Viewpoint {
                point,
                previous_point: point,
                now,
            };
            let sees_sign = |mode| {
                let factor = trace_discovery_factor(mode);
                let seen = perceive_with(&world.map, only, SEED, viewpoint, Terrain::Plain, factor);
                seen.sightings.iter().any(|s| s.tier == Tier::Sign)
            };
            walk_seen += u64::from(sees_sign(MovementMode::Walk));
            run_seen += u64::from(sees_sign(MovementMode::Run));
        }
        assert_eq!(walk_seen, windows);
        assert!(run_seen < walk_seen, "{run_seen} vs {walk_seen}");
        let rate = run_seen as f64 / windows as f64;
        assert!((rate - RUN_TRACE_DISCOVERY_FACTOR).abs() < 0.08, "{rate}");
    }
}
