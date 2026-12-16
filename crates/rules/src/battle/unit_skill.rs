//! 포획 몬스터의 고유 스킬 자동 발동 (D-044 B). 전투 AI 가 조건과 쿨다운만 보고 쓰며 난수를 쓰지 않는다.
//! 후퇴 프리셋 등으로 도주 중인 유닛은 쓰지 않는다. MP 는 쓰지 않는다.

use living_world_domain::EntityId;

use super::constants::{
    CHARGE_POWER_PERCENT, CHARGE_SPEED_FACTOR, CHARGE_TRIGGER_RANGE, MAX_COOLDOWN_CUT_PERCENT,
    PACK_HUNT_POWER_PERCENT, RANGE_EPSILON,
};
use super::events::BattleEvent;
use super::policy::{Action, choose_target};
use super::skills::Ability;
use super::state::{BattleState, Combatant};

/// 이 유닛이 쓸 수 있는 상태인가: 스킬이 해금돼 있고 쿨다운이 끝났고 도주 중이 아니다.
fn ready(unit: &Combatant, skill: Ability) -> bool {
    unit.unit_skills.contains(&skill) && unit.cooldowns.remaining(skill) == 0 && !unit.fleeing
}

/// 돌진: 표적이 근접 거리 밖 `CHARGE_TRIGGER_RANGE` 안에 있으면 두 배 속도로 달려든다.
/// 발동하면 쿨다운을 시작하고 다음 일반 공격을 강화한다. 이동 행동을 돌려준다.
pub(super) fn charge(
    state: &mut BattleState,
    index: usize,
    events: &mut Vec<BattleEvent>,
) -> Option<Action> {
    let unit = &state.units[index];
    if !ready(unit, Ability::Charge) {
        return None;
    }
    let target = choose_target(state, index)?;
    let foe = &state.units[target];
    let distance = unit.position.distance(foe.position);
    let melee = state.config.melee_range;
    if foe.fleeing
        || distance <= melee + RANGE_EPSILON
        || distance > CHARGE_TRIGGER_RANGE + RANGE_EPSILON
    {
        return None;
    }
    let step = unit.step_distance(&state.config) * CHARGE_SPEED_FACTOR;
    let to = unit.position.step_toward(foe.position, step, melee);
    let target_id = foe.id;
    let base_cooldown = Ability::Charge.spec(&state.config).cooldown_ticks;
    let cut = unit
        .traits
        .charge_cooldown_cut
        .min(MAX_COOLDOWN_CUT_PERCENT);
    let cooldown = base_cooldown * (100 - cut) / 100;
    let unit = &mut state.units[index];
    unit.cooldowns.start(Ability::Charge, cooldown);
    unit.charge_primed = true;
    events.push(skill_used(unit.id, Ability::Charge, target_id));
    Some(Action::Move(to))
}

/// 일반 공격 직전에 호출한다: 이번 공격의 위력(공격력 대비 %)을 정한다.
/// 돌진으로 달려든 뒤 첫 타 ×1.5, 아니면 쿨다운이 끝난 무리 사냥(표적 곁에 다른 아군이 있을 때) ×1.4, 아니면 100.
pub(super) fn attack_power(
    state: &mut BattleState,
    index: usize,
    target: usize,
    events: &mut Vec<BattleEvent>,
) -> u64 {
    if state.units[index].charge_primed {
        state.units[index].charge_primed = false;
        return CHARGE_POWER_PERCENT + u64::from(state.units[index].traits.charge_power);
    }
    if !ready(&state.units[index], Ability::PackHunt) || !flanked(state, index, target) {
        return 100;
    }
    let cooldown = Ability::PackHunt.spec(&state.config).cooldown_ticks;
    let target_id = state.units[target].id;
    let unit = &mut state.units[index];
    unit.cooldowns.start(Ability::PackHunt, cooldown);
    events.push(skill_used(unit.id, Ability::PackHunt, target_id));
    PACK_HUNT_POWER_PERCENT + u64::from(state.units[index].traits.pack_hunt_power)
}

/// 표적 곁(근접 거리 안)에 자기 말고 다른 아군이 있는가 (무리가 둘러쌌다).
fn flanked(state: &BattleState, index: usize, target: usize) -> bool {
    let (me, foe) = (&state.units[index], &state.units[target]);
    let reach = state.config.melee_range + RANGE_EPSILON;
    if state.spatial.is_live() {
        return state
            .spatial
            .any_within(&state.units, me.side, foe.position, reach, Some(index));
    }
    state.units.iter().enumerate().any(|(i, other)| {
        i != index
            && other.side == me.side
            && other.is_active()
            && other.position.distance(foe.position) <= reach
    })
}

fn skill_used(unit: EntityId, skill: Ability, target: EntityId) -> BattleEvent {
    BattleEvent::SkillUsed {
        unit,
        skill,
        target: Some(target),
        damage: 0,
    }
}
