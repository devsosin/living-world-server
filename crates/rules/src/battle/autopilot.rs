//! 자동 조종 (D-017): 접속이 끊긴 소유자의 플레이어 캐릭터가 스킬·테이밍을 정책대로 쓴다 (공동 전투에서는 캐릭터마다 켜고 끈다).
//! 명령 검증(`validate_command`)을 그대로 거치므로 MP·재사용 대기·사거리 규칙이 직접 입력과 같다.
//! 상태만으로 정해지는 순수한 판단이라 같은 시드·같은 로그면 같은 결과다.

use living_world_domain::EntityId;

use super::constants::{AUTOPILOT_GUARD_BELOW, AUTOPILOT_TAME_AT_OR_BELOW, RANGE_EPSILON};
use super::direct;
use super::events::BattleEvent;
use super::input::{BattleCommand, validate_command};
use super::skills::Ability;
use super::state::{BattleState, Combatant};
use super::types::Side;

/// 이번 틱에 자동 조종 중인 플레이어 캐릭터가 쓸 능력이 있으면 쓴다 (목록 순서). 유닛 행동 전에 부른다
/// (테이밍이 유닛을 목록에서 빼므로 유닛 순회 안에서는 부를 수 없다: 캐릭터마다 위치를 다시 찾는다).
pub(super) fn act(state: &mut BattleState, events: &mut Vec<BattleEvent>) {
    let drivers: Vec<EntityId> = state
        .units
        .iter()
        .filter(|u| u.is_player_character && u.autopilot)
        .map(|u| u.id)
        .collect();
    for driver in drivers {
        if let Some(index) = state.units.iter().position(|u| u.id == driver) {
            drive(state, index, events);
        }
    }
}

/// `index` 의 플레이어 캐릭터 하나의 자동 조종.
fn drive(state: &mut BattleState, index: usize, events: &mut Vec<BattleEvent>) {
    let player = &state.units[index];
    // 행동 슬롯(일반 공격 간격)이 비어 있고 도주·이탈 중이 아닐 때만 쓴다.
    if !player.is_active() || player.fleeing || player.attack_cooldown > 0 {
        return;
    }
    let actor = player.id;
    for command in candidates(state, player) {
        if let Ok(accepted) = validate_command(state, actor, &command) {
            direct::apply(state, index, accepted, events);
            return;
        }
    }
}

/// 우선순위 순 후보: 방패 방어 → 테이밍 → 화염구. 불가능한 후보는 검증에서 걸러진다.
fn candidates(state: &BattleState, player: &Combatant) -> Vec<BattleCommand> {
    let foes = || {
        state
            .units
            .iter()
            .filter(|u| u.side == Side::Hostile && u.is_active())
    };
    let mut commands = Vec::new();
    let melee = state.config.melee_range + RANGE_EPSILON;
    if player.hp_ratio() < AUTOPILOT_GUARD_BELOW
        && foes().any(|foe| player.position.distance(foe.position) <= melee)
    {
        commands.push(BattleCommand::UseSkill {
            skill: Ability::Guard,
            target: None,
        });
    }
    if player.hp_ratio() < player.policy.retreat_below {
        return commands;
    }
    let tameable =
        foes().filter(|foe| foe.is_tameable() && foe.hp_ratio() <= AUTOPILOT_TAME_AT_OR_BELOW);
    commands.extend(
        nearest_first(player, tameable.collect())
            .into_iter()
            .map(|foe| BattleCommand::Tame { target: foe.id }),
    );
    // 발견한 피해 스킬은 가까운 적부터 (미발견이면 검증이 거른다). 강타 → 조준 사격 → 화염구 순.
    for skill in [Ability::PowerStrike, Ability::AimedShot, Ability::Fireball] {
        commands.extend(
            nearest_first(player, foes().collect())
                .into_iter()
                .take(1)
                .map(|foe| BattleCommand::UseSkill {
                    skill,
                    target: Some(foe.id),
                }),
        );
    }
    commands
}

/// 가까운 순으로 정렬한다 (같은 거리면 목록 순서가 유지돼 결과가 결정적이다).
fn nearest_first<'a>(player: &Combatant, mut foes: Vec<&'a Combatant>) -> Vec<&'a Combatant> {
    foes.sort_by(|a, b| {
        player
            .position
            .distance(a.position)
            .total_cmp(&player.position.distance(b.position))
    });
    foes
}
