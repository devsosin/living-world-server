//! 전투 중 후보: 스킬·테이밍·직접 이동·자동 복귀. 활성 여부는 입력 검증(`validate_command`)과
//! 같은 규칙으로 정하므로 버튼이 켜진 명령은 다음 틱에도 거부되지 않는다 (상태가 그대로면).

use living_world_domain::EntityId;

use super::types::{ActionContext, ActionOption, Availability, CombatAction, CombatOption};
use crate::battle::{Ability, BattleCommand, BattleState, Side, Vec2, validate_command};

/// 전투 중 후보. 순서: 방패 방어, 적별 화염구, 적별 테이밍, 직접 이동, 자동 복귀.
/// 전투 상태가 없거나 끝났거나 플레이어 캐릭터가 쓰러졌으면 비어 있다. 도주는 별도 버튼이 아니다.
pub(super) fn combat_options(ctx: &ActionContext<'_>) -> Vec<ActionOption> {
    ctx.battle.map(battle_options).unwrap_or_default()
}

/// 월드 상태 없이 전투 상태만으로 만든 전투 후보 (전투 런타임이 매 틱 프레임에 싣는다).
/// `combat_options` 와 같은 목록·같은 활성 판정이다. 플레이어 캐릭터가 여럿이면 첫 캐릭터의 후보다 (`battle_options_for`).
pub fn battle_options(battle: &BattleState) -> Vec<ActionOption> {
    let first = battle.units.iter().find(|u| u.is_player_character);
    first.map_or_else(Vec::new, |player| battle_options_for(battle, player.id))
}

/// `actor` 플레이어 캐릭터의 전투 후보 (공동 전투에서는 캐릭터마다 자기 후보를 받는다).
/// 전투가 끝났거나 그 캐릭터가 쓰러졌거나 플레이어 캐릭터가 아니면 비어 있다.
pub fn battle_options_for(battle: &BattleState, actor: EntityId) -> Vec<ActionOption> {
    let Some(player) = battle
        .units
        .iter()
        .find(|u| u.id == actor && u.is_player_character && u.is_alive())
        .filter(|_| !battle.is_finished())
    else {
        return Vec::new();
    };
    let foes: Vec<EntityId> = battle
        .units
        .iter()
        .filter(|u| u.side == Side::Hostile && u.is_alive())
        .map(|u| u.id)
        .collect();
    // 발견한 스킬만 후보에 오른다 (미발견 스킬은 버튼도 없다, D-035).
    let mut actions = Vec::new();
    if player.knows(Ability::Guard) {
        actions.push(CombatAction::UseSkill {
            skill: Ability::Guard,
            target: None,
        });
    }
    for skill in [Ability::Fireball, Ability::PowerStrike, Ability::AimedShot] {
        if player.knows(skill) {
            actions.extend(foes.iter().map(|&target| CombatAction::UseSkill {
                skill,
                target: Some(target),
            }));
        }
    }
    actions.extend(foes.iter().map(|&target| CombatAction::Tame { target }));
    actions.extend([CombatAction::MoveUnit, CombatAction::SetAuto]);
    actions
        .into_iter()
        .map(|action| {
            let availability = availability(battle, player.id, player.position, &action);
            ActionOption::Combat(CombatOption {
                action,
                availability,
            })
        })
        .collect()
}

fn availability(
    battle: &BattleState,
    player: EntityId,
    position: Vec2,
    action: &CombatAction,
) -> Availability {
    let command = match *action {
        CombatAction::UseSkill { skill, target } => BattleCommand::UseSkill { skill, target },
        CombatAction::Tame { target } => BattleCommand::Tame { target },
        CombatAction::MoveUnit => BattleCommand::MoveUnit { to: position },
        CombatAction::SetAuto => BattleCommand::ResumeAuto,
    };
    match validate_command(battle, player, &command) {
        Ok(_) => Availability::Enabled,
        Err(reason) => Availability::Disabled(reason),
    }
}
