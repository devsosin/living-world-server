//! 개체 접촉 규칙 (D-010·D-015): 먼저 발견, 접근 확정, 재생 시각. 시드·시각은 인자라 순수하다.
//! 쿨다운 적용 범위는 호출하는 쪽이 정한다 (먼저 발견·기습만 건너뛰고 접근은 건너뛰지 않는다).

use living_world_domain::roamer::RoamerId;
use living_world_domain::time::GameTime;

use super::constants::{
    APPROACH_CONTACT_KM, NOTICE_PERCENT, NOTICE_RADIUS_KM, RESPAWN_HOURS, ROAMER_SEED_MIX,
};
use crate::random::{RandomSource, SeededRandom};

/// 적대 개체가 `distance_km` 떨어진 캐릭터를 `at` 의 판정에서 먼저 발견하는가.
/// 반경 밖이면 난수를 쓰지 않는다. 난수는 월드 시드·개체·판정 시각에서만 나와 같은 이동이면 같은 결과다.
pub fn notices(world_seed: u64, roamer: RoamerId, at: GameTime, distance_km: f64) -> bool {
    if distance_km > NOTICE_RADIUS_KM {
        return false;
    }
    let seed = world_seed
        ^ at.0.wrapping_mul(ROAMER_SEED_MIX)
        ^ u64::from(roamer.0).wrapping_mul(ROAMER_SEED_MIX.rotate_left(21));
    SeededRandom::new(seed).next_unit() * 100.0 < NOTICE_PERCENT
}

/// 접근하던 개체와의 거리가 접촉이 확정되는 범위 안인가.
pub fn approach_reached(distance_km: f64) -> bool {
    distance_km <= APPROACH_CONTACT_KM
}

/// `defeated_at` 에 쓰러진 무리가 다시 나타나는 시각.
pub fn respawn_at(defeated_at: GameTime) -> GameTime {
    defeated_at.plus_minutes(RESPAWN_HOURS * 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED: u64 = 7;

    #[test]
    fn nobody_notices_from_beyond_the_radius_and_nothing_is_drawn() {
        assert!(!notices(
            SEED,
            RoamerId(1),
            GameTime(600),
            NOTICE_RADIUS_KM + 0.01
        ));
    }

    #[test]
    fn the_same_inputs_give_the_same_answer() {
        for minute in 0..50 {
            let at = GameTime(minute * 600);
            assert_eq!(
                notices(SEED, RoamerId(3), at, 1.0),
                notices(SEED, RoamerId(3), at, 1.0)
            );
        }
    }

    #[test]
    fn about_forty_percent_notice_within_the_radius() {
        let hits = (0..2_000u64)
            .filter(|n| notices(SEED, RoamerId(5), GameTime(n * 600), 1.0))
            .count();
        assert!((650..950).contains(&hits), "{hits}");
    }

    #[test]
    fn contact_is_confirmed_inside_half_a_kilometre() {
        assert!(approach_reached(0.5));
        assert!(!approach_reached(0.51));
    }

    #[test]
    fn a_defeated_group_returns_six_game_hours_later() {
        assert_eq!(respawn_at(GameTime(1_000)), GameTime(1_000 + 6 * 3_600));
    }
}
