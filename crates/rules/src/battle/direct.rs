//! 플레이어 명령 적용과 직접 이동. 검증을 통과한 명령만 상태를 바꾼다.

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;

use super::constants::{
    DIRECT_HOLD_RULE_VERSION, GUARD_DURATION_TICKS, RANGE_EPSILON, SKILL_FAMILY_RULE_VERSION,
};
use super::events::BattleEvent;
use super::geometry::Vec2;
use super::input::Accepted;
use super::policy::{Action, nearest_enemy};
use super::record::record_damage;
use super::skills::{Ability, strike_damage_at};
use super::state::BattleState;
use super::tame;

/// 검증된 명령을 플레이어 캐릭터(`player`)에게 적용한다. 스킬·테이밍은 이번 틱의 행동 슬롯을 쓴다.
pub(super) fn apply(
    state: &mut BattleState,
    player: usize,
    accepted: Accepted,
    events: &mut Vec<BattleEvent>,
) {
    match accepted {
        Accepted::Move(to) => state.units[player].move_target = Some(to),
        Accepted::Auto => state.units[player].move_target = None,
        Accepted::Autopilot(on) => {
            let unit = &mut state.units[player];
            unit.autopilot = on;
            unit.move_target = None;
        }
        Accepted::Skill { ability, target } => {
            let damage = cast(state, player, ability, target);
            events.push(BattleEvent::SkillUsed {
                unit: state.units[player].id,
                skill: ability,
                target,
                damage,
            });
            let defeated = target.filter(|id| state.units.iter().any(|u| u.id == *id && u.hp == 0));
            events.extend(defeated.map(|unit| BattleEvent::Defeated { unit }));
        }
        Accepted::Tame { target } => {
            pay(state, player, Ability::Tame, 1);
            state.units[player].counters.tame_attempts += 1;
            tame::attempt(state, player, target, events);
        }
    }
}

/// 이동 입력이 남아 있으면 이번 틱 행동을 정한다: 일반 공격이 가능하면 공격, 아니면 목표로 이동.
pub(super) fn decide(state: &BattleState, index: usize) -> Option<Action> {
    let unit = &state.units[index];
    let to = unit.move_target?;
    let melee = unit.attack_range + RANGE_EPSILON;
    let reach = |foe: usize| {
        let fled = state.units[foe].fleeing;
        melee
            + if fled {
                unit.step_distance(&state.config)
            } else {
                0.0
            }
    };
    if unit.attack_cooldown == 0
        && let Some(foe) = nearest_enemy(state, index)
        && unit.position.distance(state.units[foe].position) <= reach(foe)
    {
        return Some(Action::Attack(foe));
    }
    let next = unit
        .position
        .step_toward(to, unit.step_distance(&state.config), 0.0);
    if holds_position(state, index, next) {
        return Some(Action::Idle);
    }
    Some(Action::Move(next))
}

/// 공격 대기 중이고 가장 가까운 적이 사거리 안이면, 그 적에게 더 다가가는 걸음은 하지 않는다 (규칙 25).
/// 멀어지거나 같은 거리를 유지하는 걸음은 막지 않아 수동 후퇴는 그대로 된다.
fn holds_position(state: &BattleState, index: usize, next: Vec2) -> bool {
    let unit = &state.units[index];
    if state.rule_version < DIRECT_HOLD_RULE_VERSION || unit.attack_cooldown == 0 {
        return false;
    }
    let Some(foe) = nearest_enemy(state, index) else {
        return false;
    };
    let foe_pos = state.units[foe].position;
    unit.position.distance(foe_pos) <= unit.attack_range + RANGE_EPSILON
        && next.distance(foe_pos) < unit.position.distance(foe_pos)
}

/// 이동한 뒤 목표에 닿았으면 직접 이동을 끝낸다.
pub(super) fn arrive(state: &mut BattleState, index: usize) {
    let unit = &mut state.units[index];
    if unit
        .move_target
        .is_some_and(|to| unit.position.distance(to) <= RANGE_EPSILON)
    {
        unit.move_target = None;
    }
}

fn cast(state: &mut BattleState, player: usize, ability: Ability, target: Option<EntityId>) -> u32 {
    // 검증을 통과했으므로 숙련 단계를 읽을 수 있다 (옛 동작이면 1).
    let mastery = state.units[player].mastery_of(ability).unwrap_or(1);
    pay(state, player, ability, mastery);
    match (ability, target) {
        (Ability::Guard, _) => {
            let unit = &mut state.units[player];
            unit.guard_ticks = GUARD_DURATION_TICKS;
            unit.guard_defense = Ability::guard_defense(mastery);
            unit.counters.record_use(ability);
            0
        }
        (skill, Some(id)) if skill.is_strike() => {
            let foe = state.units.iter().position(|u| u.id == id);
            foe.map_or(0, |foe| strike(state, player, foe, skill, mastery))
        }
        _ => 0,
    }
}

/// 피해 스킬: 반드시 맞는다. 피해가 들어갔을 때만 사용·적중으로 센다 (효과 있는 사용만).
pub(super) fn strike(
    state: &mut BattleState,
    player: usize,
    foe: usize,
    skill: Ability,
    mastery: u32,
) -> u32 {
    let attacker = skill_attacker(state, player, skill);
    let dealt = strike_damage_at(
        state.rule_version,
        &attacker,
        &state.units[foe].effective_stats(),
        skill.power_percent(mastery),
    )
    .min(state.units[foe].hp);
    record_damage(state, player, foe, dealt);
    if dealt > 0 {
        let counters = &mut state.units[player].counters;
        counters.skill_hits += 1;
        counters.record_use(skill);
        state.units[foe].counters.hits_taken += 1;
    }
    dealt
}

/// 피해 스킬을 쓰는 유닛의 능력치: 28 부터 로드아웃이 스킬 계열 공격값을 실었으면 공격력만 그 값이다 (`scales_as`).
fn skill_attacker(state: &BattleState, unit: usize, skill: Ability) -> Attributes {
    let unit = &state.units[unit];
    let mut stats = unit.stats;
    if state.rule_version >= SKILL_FAMILY_RULE_VERSION
        && let Some(attack) = unit.skill_attack(skill)
    {
        stats.attack = attack;
    }
    stats
}

/// MP·재사용 대기·행동 슬롯(일반 공격 간격)을 치른다.
fn pay(state: &mut BattleState, player: usize, ability: Ability, mastery: u32) {
    let spec = ability.spec_at(&state.config, mastery);
    let interval = state.config.attack_interval_ticks;
    let unit = &mut state.units[player];
    unit.mp -= spec.mp_cost;
    unit.cooldowns.start(ability, spec.cooldown_ticks);
    unit.attack_cooldown = unit.attack_cooldown.max(interval);
}
