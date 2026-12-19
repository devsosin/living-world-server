//! 테이밍 판정. 시도 조건·비용(거리·재사용 대기·행동 슬롯)은 `input`·`direct` 가 이미 처리했다.

use living_world_domain::EntityId;

use super::constants::TIMIDITY_RULE_VERSION;
use super::events::BattleEvent;
use super::state::BattleState;
use crate::capture::{TameProfile, TamedMonster, capture_chance, timidity_capture_modifier};
use crate::random::RandomSource;
use crate::variant::capture_percent;

/// `player` 의 `target` 테이밍을 판정한다. 난수는 시도마다 한 번 뽑는다. 성공하면 대상을 전투에서
/// 빼 `state.tamed` 에 기록하고(그 뒤 인덱스가 밀리므로 `player` 는 더 쓰지 않는다), 실패하면 전투는 계속된다.
pub(super) fn attempt(
    state: &mut BattleState,
    player: usize,
    target: EntityId,
    events: &mut Vec<BattleEvent>,
) {
    let Some(foe) = state.units.iter().position(|u| u.id == target) else {
        return;
    };
    let Some(profile) = state.units[foe].tame.as_ref() else {
        return;
    };
    let rarity = state.units[foe]
        .variant
        .as_ref()
        .and_then(|variant| variant.rarity);
    // 20 부터 겁 많은 개체는 더 어렵다 (D-143). 보정은 하한·상한으로 자르기 전에 더한다.
    let timid_shift = if state.rule_version >= TIMIDITY_RULE_VERSION {
        timidity_capture_modifier(state.units[foe].timidity)
    } else {
        0.0
    };
    let scaled = TameProfile {
        base_rate: profile.base_rate * f64::from(capture_percent(rarity)) / 100.0 + timid_shift,
        ..profile.clone()
    };
    let chance = capture_chance(
        &scaled,
        state.units[foe].hp_ratio(),
        state.units[player].taming_skill,
    );
    let success = state.rng.next_unit() < chance;
    let tamer = state.units[player].id;
    events.push(BattleEvent::TameAttempted {
        unit: tamer,
        target,
        success,
    });
    if success {
        let unit = state.units.remove(foe);
        state.tamed.push(TamedMonster {
            id: unit.id,
            species: unit.tame.and_then(|profile| profile.species),
            stats: unit.stats,
            hp: unit.hp,
            tick: state.tick,
            variant: unit.variant,
            tamer: Some(tamer),
        });
    }
}
