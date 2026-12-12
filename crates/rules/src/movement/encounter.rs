//! 이동 중 조우 판정 (난수는 인자).

use living_world_domain::ids::EncounterTableId;
use living_world_domain::map::GameMap;

use super::checkpoint::Checkpoint;
use super::constants::{ENCOUNTER_INTERVAL_MINUTES, ENCOUNTER_PERCENT_PER_DANGER};
use super::hazard::{danger_at, encounter_table_at};
use super::travel::Travel;
use crate::probability::clamp_probability;
use crate::random::RandomSource;

/// 판정 지점에서 조우가 일어나면 쓸 조우 테이블을 돌려준다. 테이블이 없으면 난수를 쓰지 않고 `None`.
/// 확률 = 판정 지점의 위험도 × 10% × (구간 길이 ÷ 10분). 판정 지점은 경로 위 그 시각의 좌표다.
pub fn roll_encounter(
    map: &GameMap,
    travel: &Travel,
    checkpoint: &Checkpoint,
    rng: &mut impl RandomSource,
) -> Option<EncounterTableId> {
    let point = travel.path.sample_at(checkpoint.elapsed_seconds).point;
    let table = encounter_table_at(map, point)?;
    let danger = danger_at(map, point);
    let full = f64::from(u32::from(danger) * ENCOUNTER_PERCENT_PER_DANGER) / 100.0;
    let interval_seconds = f64::from(ENCOUNTER_INTERVAL_MINUTES * 60);
    let chance = clamp_probability(full * checkpoint.piece_seconds as f64 / interval_seconds);
    (rng.next_unit() < chance).then_some(table)
}
