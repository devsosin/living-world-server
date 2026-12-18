//! 플레이어 입력 명령과 검증. 직접 조작은 플레이어 캐릭터만 한다.

use living_world_domain::EntityId;
use living_world_domain::character::StatKind;
use living_world_domain::item::WeaponType;
use thiserror::Error;

use super::constants::SKILL_FAMILY_RULE_VERSION;
use super::geometry::Vec2;
use super::skills::Ability;
use super::state::{BattleState, Combatant};

/// 플레이어 입력. `(틱, 명령)` 로그에 그대로 기록되어 재생된다.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum BattleCommand {
    /// 목표 지점으로 이동. 도착 또는 `ResumeAuto` 전까지 자동 이동을 대체한다.
    MoveUnit { to: Vec2 },
    /// 스킬 사용 (화염구는 적 대상, 방패 방어는 대상 없음).
    UseSkill {
        skill: Ability,
        target: Option<EntityId>,
    },
    /// 테이밍 시도. 조건·비용은 여기서 검증하고 판정은 `tame` 모듈이 한다.
    Tame { target: EntityId },
    /// 직접 입력을 끝내고 자동 행동으로 돌아간다.
    ResumeAuto,
    /// 자동 조종 전환: 켜면 플레이어 캐릭터가 입력 없이도 스킬·테이밍을 정책대로 쓴다 (D-017).
    /// 접속이 끊긴 전투에서 엔진이 낸다. 클라이언트 입력으로는 만들 수 없다.
    Autopilot { on: bool },
}

/// 명령 거부 사유.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CommandError {
    #[error("이미 끝난 전투다")]
    BattleEnded,
    #[error("플레이어 캐릭터만 직접 조작할 수 있다")]
    NotPlayerUnit,
    #[error("MP 가 부족하다")]
    NotEnoughMp,
    #[error("재사용 대기 중이다")]
    OnCooldown,
    #[error("사거리 밖이다")]
    OutOfRange,
    #[error("대상이 올바르지 않다")]
    InvalidTarget,
    #[error("스킬이 아니다")]
    InvalidSkill,
    #[error("포획할 수 없는 종이다")]
    NotTameable,
    /// 스킬 사용 스탯 요건 미달 (D-039). 발견한 스킬에만 나타나므로 요건 값을 알려 줘도 된다.
    #[error("{} {required} 이상이 필요하다", stat_label(*stat))]
    RequirementNotMet { stat: StatKind, required: u32 },
    /// 무기 기술인데 그 계열 무기를 들고 있지 않다 (28 부터, 소유자 결정 2026-12-18).
    #[error("{} 계열 무기가 필요하다", weapon_label(*weapon))]
    WeaponRequired { weapon: WeaponType },
}

/// 무기 계열 이름 (오류 문구용).
fn weapon_label(weapon: WeaponType) -> &'static str {
    match weapon {
        WeaponType::Sword => "검",
        WeaponType::Staff => "지팡이",
        WeaponType::Dagger => "단검",
        WeaponType::Bow => "활",
    }
}

/// 요건 문구의 능력치 이름.
fn stat_label(stat: StatKind) -> &'static str {
    match stat {
        StatKind::MaxHp => "최대 HP",
        StatKind::MaxMp => "최대 MP",
        StatKind::Attack => "공격",
        StatKind::Defense => "방어",
        StatKind::Accuracy => "명중",
        StatKind::Evasion => "회피",
    }
}

/// 검증을 통과한 명령. 대상은 확인된 값이다.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Accepted {
    /// 맵 안으로 자른 목표 지점.
    Move(Vec2),
    Skill {
        ability: Ability,
        target: Option<EntityId>,
    },
    Tame {
        target: EntityId,
    },
    Auto,
    Autopilot(bool),
}

/// 지금 상태(`battle.tick`)에서 `actor` 가 이 명령을 낼 수 있는지 본다. 상태는 바꾸지 않는다.
/// 확인 순서: 전투 종료 → 조작 권한 → 대상 → 재사용 대기 → MP → 사거리.
pub fn validate_command(
    battle: &BattleState,
    actor: EntityId,
    command: &BattleCommand,
) -> Result<Accepted, CommandError> {
    if battle.is_finished() {
        return Err(CommandError::BattleEnded);
    }
    let player = battle
        .units
        .iter()
        .find(|u| u.id == actor && u.is_player_character && u.is_active())
        .ok_or(CommandError::NotPlayerUnit)?;
    match *command {
        BattleCommand::ResumeAuto => Ok(Accepted::Auto),
        BattleCommand::Autopilot { on } => Ok(Accepted::Autopilot(on)),
        BattleCommand::MoveUnit { to } => {
            if !to.x.is_finite() || !to.y.is_finite() {
                return Err(CommandError::InvalidTarget);
            }
            Ok(Accepted::Move(battle.config.clamp_to_map(to)))
        }
        BattleCommand::UseSkill { skill, target } => use_skill(battle, player, skill, target),
        BattleCommand::Tame { target } => {
            let foe = hostile(battle, target)?;
            if !foe.is_tameable() {
                return Err(CommandError::NotTameable);
            }
            check_ability(battle, player, Ability::Tame, Some(foe))?;
            Ok(Accepted::Tame { target })
        }
    }
}

fn use_skill(
    battle: &BattleState,
    player: &Combatant,
    skill: Ability,
    target: Option<EntityId>,
) -> Result<Accepted, CommandError> {
    if skill == Ability::Tame {
        return Err(CommandError::InvalidSkill);
    }
    // 발견하지 못한 스킬은 존재하지 않는 스킬과 같은 답이다 (정보를 흘리지 않는다).
    player.mastery_of(skill)?;
    let foe = if skill.is_strike() {
        let id = target.ok_or(CommandError::InvalidTarget)?;
        Some(hostile(battle, id)?)
    } else if target.is_some() {
        return Err(CommandError::InvalidTarget);
    } else {
        None
    };
    check_ability(battle, player, skill, foe)?;
    Ok(Accepted::Skill {
        ability: skill,
        target,
    })
}

/// 살아 있는 적 유닛. 아군(부대)이나 없는 ID 는 대상이 될 수 없다.
fn hostile(battle: &BattleState, id: EntityId) -> Result<&Combatant, CommandError> {
    battle
        .units
        .iter()
        .find(|u| u.id == id && u.is_active() && u.side == super::types::Side::Hostile)
        .ok_or(CommandError::InvalidTarget)
}

fn check_ability(
    battle: &BattleState,
    player: &Combatant,
    ability: Ability,
    foe: Option<&Combatant>,
) -> Result<(), CommandError> {
    let mastery = player.mastery_of(ability)?;
    let spec = ability.spec_at(&battle.config, mastery);
    if player.cooldowns.remaining(ability) > 0 {
        return Err(CommandError::OnCooldown);
    }
    if player.mp < spec.mp_cost {
        return Err(CommandError::NotEnoughMp);
    }
    let range_bonus = if battle.rule_version >= SKILL_FAMILY_RULE_VERSION {
        player.skill_range_bonus(ability)
    } else {
        0.0
    };
    if let (Some(range), Some(foe)) = (spec.range, foe)
        && player.position.distance(foe.position)
            > range + range_bonus + super::constants::RANGE_EPSILON
    {
        return Err(CommandError::OutOfRange);
    }
    Ok(())
}
