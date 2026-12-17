//! 적의 카탈로그 스킬 사용 (D-081). 종 데이터가 준 스킬(`guard`·`power_strike`·`aimed_shot`·`fireball`)을
//! 전투 AI 가 조건과 재사용 대기만 보고 쓴다. MP 를 쓰지 않고 난수도 쓰지 않는다 (포획 몬스터 고유 스킬과 같다).
//! 쓴 기록은 유닛 카운터에 남아 전투 뒤 "적이 쓴 스킬을 목격(D-068)"과 익힘 조건(D-080)의 입력이 된다.
//! 스킬은 일반 공격의 행동 슬롯을 쓴다 (한 틱에 스킬과 일반 공격을 같이 하지 않는다).

use super::constants::{ENEMY_GUARD_DEFENSE_BONUS, GUARD_DURATION_TICKS, RANGE_EPSILON};
use super::direct;
use super::events::BattleEvent;
use super::policy::choose_target;
use super::skills::Ability;
use super::state::{BattleState, Combatant};
use super::types::Side;

/// 방패 방어는 HP 가 이 비율 미만일 때 쓴다 (자동 조종과 같은 기준).
const GUARD_BELOW: f64 = 0.5;

/// 쓰는 우선순위: 근접 강타 → 먼 거리 사격 → 화염구 → 방어.
const PRIORITY: [Ability; 4] = [
    Ability::PowerStrike,
    Ability::AimedShot,
    Ability::Fireball,
    Ability::Guard,
];

/// 이 틱에 이 적이 스킬을 쓸 수 있으면 쓰고 `true`. 쓰면 행동 슬롯(일반 공격 간격)을 쓴다.
pub(super) fn act(state: &mut BattleState, index: usize, events: &mut Vec<BattleEvent>) -> bool {
    let unit = &state.units[index];
    if unit.side != Side::Hostile
        || unit.fleeing
        || unit.attack_cooldown > 0
        || unit
            .unit_skills
            .iter()
            .all(|skill| !PRIORITY.contains(skill))
    {
        return false;
    }
    let Some(target) = choose_target(state, index) else {
        return false;
    };
    for skill in PRIORITY {
        if ready(&state.units[index], skill) && fits(state, index, target, skill) {
            cast(state, index, target, skill, events);
            return true;
        }
    }
    false
}

fn ready(unit: &Combatant, skill: Ability) -> bool {
    unit.unit_skills.contains(&skill) && unit.cooldowns.remaining(skill) == 0
}

/// 지금 상황에 이 스킬을 쓸 만한가.
pub(super) fn fits(state: &BattleState, index: usize, target: usize, skill: Ability) -> bool {
    let (unit, foe) = (&state.units[index], &state.units[target]);
    let distance = unit.position.distance(foe.position);
    let melee = state.config.melee_range + RANGE_EPSILON;
    match skill {
        Ability::PowerStrike => distance <= melee,
        Ability::AimedShot | Ability::Fireball => {
            let range = skill.spec(&state.config).range.unwrap_or(0.0);
            distance <= range + RANGE_EPSILON && distance > melee
        }
        Ability::Guard => {
            unit.guard_ticks == 0
                && unit.hp_ratio() < GUARD_BELOW
                && has_foe_within(state, unit, melee)
        }
        Ability::Tame | Ability::PackHunt | Ability::Charge => false,
    }
}

pub(super) fn cast(
    state: &mut BattleState,
    index: usize,
    target: usize,
    skill: Ability,
    events: &mut Vec<BattleEvent>,
) {
    let spec = skill.spec(&state.config);
    let interval = state.config.attack_interval_ticks;
    let target_id = state.units[target].id;
    let unit = &mut state.units[index];
    unit.cooldowns.start(skill, spec.cooldown_ticks);
    unit.attack_cooldown = interval;
    let (damage, target_event) = if skill == Ability::Guard {
        unit.guard_ticks = GUARD_DURATION_TICKS;
        unit.guard_defense = ENEMY_GUARD_DEFENSE_BONUS;
        unit.counters.record_use(skill);
        (0, None)
    } else {
        let dealt = direct::strike(state, index, target, skill, 1);
        (dealt, Some(target_id))
    };
    events.push(BattleEvent::SkillUsed {
        unit: state.units[index].id,
        skill,
        target: target_event,
        damage,
    });
    if state.units[target].hp == 0 && target_event.is_some() {
        events.push(BattleEvent::Defeated { unit: target_id });
    }
}

/// 근접 거리 안에 적이 있는가.
fn has_foe_within(state: &BattleState, unit: &Combatant, melee: f64) -> bool {
    if state.spatial.is_live() {
        let foes = match unit.side {
            Side::Allied => Side::Hostile,
            Side::Hostile => Side::Allied,
        };
        return state
            .spatial
            .any_within(&state.units, foes, unit.position, melee, None);
    }
    state.units.iter().any(|other| {
        other.side != unit.side
            && other.is_active()
            && other.position.distance(unit.position) <= melee
    })
}
