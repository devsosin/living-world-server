//! 전투 상태와 시작.

use std::collections::{HashMap, HashSet};

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::map::BattleTerrain;
use living_world_domain::monster::{SPEED_PERCENT_BASE, Variant};
use living_world_domain::unit::{FormationCell, Tactic};

use super::config::BattleConfig;
use super::constants::{
    ALLY_FLEE_RULE_VERSION, ALLY_SKILL_RULE_VERSION, GUARD_DEFENSE_BONUS, LEADERSHIP_RULE_VERSION,
    MORALE_MAX, RANGE_QUARTER, RANGE_RULE_VERSION, STAT_INPUT_RULE_VERSION, TIMIDITY_RULE_VERSION,
    UNIT_STAT_INPUT_RULE_VERSION,
};
use super::counters::BattleCounters;
use super::errors::BattleError;
use super::flee::army_morale_multiplier;
use super::formation::place_allied;
use super::geometry::Vec2;
use super::input::CommandError;
use super::loadout::SkillLoadout;
use super::logged::LoggedCommand;
use super::look::UnitLook;
use super::outcome::BattleOutcome;
use super::policy::AutoPolicy;
use super::skills::Ability;
use super::skills::Cooldowns;
use super::spatial::SpatialIndex;
use super::types::{
    BattleId, BattleParticipant, BattleSetup, Bounty, Side, Temper, Tick, UnitCombat,
};
use crate::capture::{TameProfile, TamedMonster};
use crate::random::SeededRandom;
use crate::variant::TraitEffects;

/// 한 줄에 놓는 최대 인원. 9명부터는 첫 유닛이 경계 3 이내(32 ÷ 10 < 3.2 아래로)에 든다.
const ROWS_PER_COLUMN: usize = 8;
/// 줄이 늘 때 안쪽으로 물러나는 거리 (단위).
const COLUMN_GAP: f64 = 2.5;

/// 전투 중인 유닛 하나.
#[derive(Debug, Clone, PartialEq)]
pub struct Combatant {
    pub id: EntityId,
    pub side: Side,
    pub is_player_character: bool,
    pub stats: Attributes,
    pub hp: u32,
    pub mp: u32,
    pub tactic: Tactic,
    /// 입력이 없을 때의 자동 행동 정책 (시작 시 프리셋에서 채운다).
    pub policy: AutoPolicy,
    pub position: Vec2,
    /// 다음 일반 공격까지 남은 틱.
    pub attack_cooldown: u32,
    /// 스킬·테이밍 재사용 대기.
    pub cooldowns: Cooldowns,
    /// 방패 방어가 남은 틱.
    pub guard_ticks: u32,
    /// 방패 방어가 주는 방어 가산 (숙련으로 늘어난다).
    pub guard_defense: u32,
    /// 이동 입력의 목표. 있으면 도착 전까지 자동 이동을 대체한다.
    pub move_target: Option<Vec2>,
    pub tame: Option<TameProfile>,
    pub taming_skill: u32,
    pub bounty: Bounty,
    /// 지금까지 준 피해 합.
    pub damage_dealt: u32,
    /// 지금까지 받은 피해 합.
    pub damage_taken: u32,
    /// 전투 중 가장 낮았던 HP (스킬 발견 조건이 읽는다).
    pub lowest_hp: u32,
    /// 사용·적중 기록 (전투 끝에 스킬·무기 숙련이 읽는다).
    pub counters: BattleCounters,
    /// 쓸 수 있는 스킬. 플레이어 캐릭터에만 있고, 없으면 옛 동작이다.
    pub loadout: Option<SkillLoadout>,
    /// 외형 단서 (스프라이트 선택용, 규칙에 영향 없음).
    pub look: Option<UnitLook>,
    /// 가장자리로 이탈한 틱. 있으면 전투를 떠난 유닛이다 (HP 는 그 시점 그대로).
    /// 사기 (0~1, 시작 1). 받은 피해·아군 쓰러짐·이탈로 줄고 천천히 회복한다 (`rules::war` 의 사기와 별개).
    pub morale: f64,
    /// 도주 중인지. 한 번 시작하면 가장자리로 이동하고 공격하지 않으며 표적은 된다.
    pub fleeing: bool,
    /// 종 겁 (D-142, 서버 전용). 20 부터 적의 도주 확률 곱과 포획 보정에 쓴다.
    pub timidity: u32,
    /// 자극받은 중립 태도인가 (도주 임계 35%).
    pub provoked: bool,
    /// 아군 도주 확률에 곱하는 보정 (부대 사기 × 통솔, 22 부터). 적·플레이어는 1.
    pub flee_scale: f64,
    /// 해금한 고유 스킬(자동 발동, design/26). 포획 몬스터 아군에게만 있다.
    pub unit_skills: Vec<Ability>,
    /// 용병·병사의 스킬 사용 순서 (23 부터). 비어 있으면 스킬 없이 일반 공격이다.
    pub skill_order: Vec<Ability>,
    /// 포획 몬스터 아군의 레벨 (표시용, 규칙에 영향 없음).
    pub level: Option<u32>,
    /// 능력치에서 나온 치명타 확률 (1/100 %p). 특성의 치명타(`TraitEffects::crit_points`)와 더해 45% 로 자른다 (D-138).
    pub crit_basis_points: u32,
    /// 일반 공격 속도 (기준 100 의 %, 상한 125). 틱마다 `attack_progress` 에 쌓여 100 이 찰 때마다 대기가 1틱 준다.
    pub attack_speed_percent: u32,
    /// 일반 공격 대기에 쌓인 진행량 (0..100). 속도 100% 에서는 늘 0 이라 옛 동작과 같다.
    pub attack_progress: u32,
    /// 이동 속도 (기준 100 의 %). 이동·도주·돌진 거리에 곱한다 (D-056).
    pub speed_percent: u32,
    /// 일반 공격 사거리 (단위). 24 부터 유닛마다 다르고 그 아래는 늘 근접 사거리다.
    pub attack_range: f64,
    /// 개체 변이 (D-045). 적 몬스터와 포획 몬스터 아군에게 있고 일반 개체(옛 입력)는 `None`.
    pub variant: Option<Variant>,
    /// 개체 특성의 전투 효과 (`resolve_effects` 결과). 특성이 없으면 모두 0.
    pub traits: TraitEffects,
    /// 돌진으로 달려든 뒤 아직 치지 않았다면 다음 일반 공격이 강화된다.
    pub charge_primed: bool,
    pub withdrawn_at: Option<Tick>,
    /// 이 유닛을 거느린 플레이어 캐릭터 (아군만, 플레이어 캐릭터는 자기 자신). 적은 `None`.
    pub owner: Option<EntityId>,
    /// 자동 조종 중인가 (플레이어 캐릭터만, D-017): 접속이 끊긴 소유자의 캐릭터가 스킬·테이밍을 정책대로 쓴다.
    pub autopilot: bool,
}

impl Combatant {
    /// 일반 공격 대기를 한 틱 줄인다. 공격 속도가 100% 보다 빠르면 누적 진행량이 100 을 넘을 때 한 틱 더 준다 (정수 누적, 결정론).
    pub fn tick_attack_cooldown(&mut self) {
        if self.attack_cooldown == 0 {
            return;
        }
        self.attack_progress += self.attack_speed_percent.max(1);
        let ticks = self.attack_progress / SPEED_PERCENT_BASE;
        self.attack_progress %= SPEED_PERCENT_BASE;
        self.attack_cooldown = self.attack_cooldown.saturating_sub(ticks);
    }

    /// 방패 방어 같은 지속 효과를 반영한 능력치.
    pub fn effective_stats(&self) -> Attributes {
        let mut stats = self.stats;
        if self.guard_ticks > 0 {
            stats.defense = stats.defense.saturating_add(self.guard_defense);
        }
        stats
    }

    /// 로드아웃이 실은 이 스킬의 계열 공격값 (28 부터 읽는다).
    pub fn skill_attack(&self, ability: Ability) -> Option<u32> {
        self.loadout
            .as_ref()?
            .grants
            .iter()
            .find(|grant| grant.ability == ability)?
            .attack
    }

    /// 로드아웃이 실은 이 스킬의 사거리 보정 (단위, 28 부터 읽는다).
    pub fn skill_range_bonus(&self, ability: Ability) -> f64 {
        let quarters = self
            .loadout
            .as_ref()
            .and_then(|loadout| loadout.grants.iter().find(|grant| grant.ability == ability))
            .map_or(0, |grant| grant.range_quarters);
        f64::from(quarters) * RANGE_QUARTER
    }

    /// 이 능력의 숙련 단계. 미발견(또는 스킬이 아님)이면 `InvalidSkill`, 스탯 요건 미달이면 `RequirementNotMet`.
    /// 테이밍은 스킬이 아니라 언제나 쓸 수 있다 (처음 시도가 조련을 발견하게 한다).
    pub fn mastery_of(&self, ability: Ability) -> Result<u32, CommandError> {
        if ability == Ability::Tame {
            return Ok(1);
        }
        let Some(loadout) = &self.loadout else {
            // 옛 동작: 로드아웃이 없으면 화염구·방패 방어만, 숙련 1.
            return matches!(ability, Ability::Fireball | Ability::Guard)
                .then_some(1)
                .ok_or(CommandError::InvalidSkill);
        };
        let grant = loadout
            .grants
            .iter()
            .find(|grant| grant.ability == ability)
            .ok_or(CommandError::InvalidSkill)?;
        if let Some(weapon) = grant.requires_weapon {
            return Err(CommandError::WeaponRequired { weapon });
        }
        match grant.unmet {
            Some(unmet) => Err(CommandError::RequirementNotMet {
                stat: unmet.stat,
                required: unmet.required,
            }),
            None => Ok(grant.mastery),
        }
    }

    /// 후보로 보여 줄 능력인가: 발견한 스킬(요건 미달 포함)이거나 테이밍.
    pub fn knows(&self, ability: Ability) -> bool {
        !matches!(self.mastery_of(ability), Err(CommandError::InvalidSkill))
    }

    /// 틱 한 번에 이동하는 거리 (이 유닛의 속도).
    pub fn step_distance(&self, config: &BattleConfig) -> f64 {
        config.step_distance() * f64::from(self.speed_percent) / f64::from(SPEED_PERCENT_BASE)
    }

    /// 도주 중 틱 한 번에 이동하는 거리.
    pub fn flee_step_distance(&self, config: &BattleConfig) -> f64 {
        self.step_distance(config) * config.flee_speed_factor
    }

    /// 포획 가능 종인지.
    pub fn is_tameable(&self) -> bool {
        self.tame.is_some()
    }

    pub fn is_alive(&self) -> bool {
        self.hp > 0
    }

    /// 살아 있고 전투에 남아 있는지. 이탈한 유닛은 이동·공격·표적·판정에서 빠진다.
    pub fn is_active(&self) -> bool {
        self.is_alive() && self.withdrawn_at.is_none()
    }

    /// 이탈했는지.
    pub fn is_withdrawn(&self) -> bool {
        self.withdrawn_at.is_some()
    }

    /// 받은 피해 합이 최대 HP 에서 차지하는 비율 (0.0..=1.0). 이탈한 적의 보상 비율이다.
    pub fn damage_share(&self) -> f64 {
        if self.stats.max_hp == 0 {
            return 0.0;
        }
        (f64::from(self.damage_taken) / f64::from(self.stats.max_hp)).min(1.0)
    }

    /// 남은 HP 비율 (0.0..=1.0).
    pub fn hp_ratio(&self) -> f64 {
        if self.stats.max_hp == 0 {
            return 0.0;
        }
        (f64::from(self.hp) / f64::from(self.stats.max_hp)).min(1.0)
    }
}

/// 진행 중이거나 끝난 전투. 시드는 밖으로 공개하지 않고 `seed()` 로 서버 기록용으로만 읽는다.
#[derive(Debug, Clone)]
pub struct BattleState {
    pub battle_id: BattleId,
    pub config: BattleConfig,
    pub tick: Tick,
    pub units: Vec<Combatant>,
    pub outcome: Option<BattleOutcome>,
    /// 전투 배경 지형 (표시용). 모르면 `None`.
    pub terrain: Option<BattleTerrain>,
    pub(super) tamed: Vec<TamedMonster>,
    /// 표적·인접 탐색 색인. 틱 안에서만 쓴다 (`step` 이 만들고 거둔다).
    pub(super) spatial: SpatialIndex,
    pub(super) rule_version: u32,
    pub(super) seed: u64,
    pub(super) rng: SeededRandom,
    pub(super) command_log: Vec<LoggedCommand>,
    /// 플레이어 캐릭터가 둘 이상인가 (공동 전투): 도주는 개인이고 종료 판정이 다르다. 하나뿐이면 옛 동작 그대로다.
    pub(super) joint: bool,
}

impl BattleState {
    /// 서버 기록용 시드 (클라이언트에 보내지 않는다).
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// 전투를 시작할 때의 규칙 버전.
    pub fn rule_version(&self) -> u32 {
        self.rule_version
    }

    /// 지금까지 적용된 명령 로그.
    pub fn command_log(&self) -> &[LoggedCommand] {
        &self.command_log
    }

    /// 이 전투에서 포획한 개체 (전투에서는 빠진 상태). 전투가 끝나도 남는다.
    pub fn tamed(&self) -> &[TamedMonster] {
        &self.tamed
    }

    /// 플레이어 캐릭터가 둘 이상인 공동 전투인가 (D-188).
    pub fn is_joint(&self) -> bool {
        self.joint
    }

    /// 포획한 개체 중 `keep` 이 참인 것만 남긴다 (공동 전투에서 소유자별 결과를 만들 때 쓴다).
    pub fn retain_tamed(&mut self, keep: impl FnMut(&TamedMonster) -> bool) {
        self.tamed.retain(keep);
    }

    pub fn is_finished(&self) -> bool {
        self.outcome.is_some()
    }
}

/// 유닛별로 따로 들어오는 입력 묶음 (`place` 의 인자 수를 줄인다).
struct PerUnit<'a> {
    looks: &'a [(EntityId, UnitLook)],
    unit_skills: &'a [(EntityId, Vec<Ability>)],
    unit_levels: &'a [(EntityId, u32)],
    unit_speeds: &'a [(EntityId, u32)],
    unit_variants: &'a [(EntityId, Variant)],
    unit_traits: &'a [(EntityId, TraitEffects)],
    unit_combat: &'a [(EntityId, UnitCombat)],
    unit_temper: &'a [(EntityId, Temper)],
    unit_ranges: &'a [(EntityId, f64)],
    unit_skill_orders: &'a [(EntityId, Vec<Ability>)],
    army_morale: Option<u32>,
    unit_leadership_flee: &'a [(EntityId, f64)],
    formation: &'a [FormationCell],
    loadouts: &'a [(EntityId, SkillLoadout)],
    unit_owners: &'a [(EntityId, EntityId)],
}

/// 참가자를 검증하고 진영별 시작 위치에 놓아 전투를 시작한다.
pub fn start_battle(setup: BattleSetup) -> Result<BattleState, BattleError> {
    validate(&setup.participants)?;
    let units = place(
        &setup.config,
        setup.participants,
        setup.loadout,
        PerUnit {
            looks: &setup.looks,
            unit_skills: &setup.unit_skills,
            unit_levels: &setup.unit_levels,
            unit_speeds: &setup.unit_speeds,
            unit_variants: &setup.unit_variants,
            unit_traits: &setup.unit_traits,
            unit_combat: &setup.unit_combat,
            unit_temper: &setup.unit_temper,
            unit_ranges: &setup.unit_ranges,
            unit_skill_orders: &setup.unit_skill_orders,
            army_morale: setup.army_morale,
            unit_leadership_flee: &setup.unit_leadership_flee,
            formation: &setup.formation,
            loadouts: &setup.loadouts,
            unit_owners: &setup.unit_owners,
        },
    )?;
    let rule_version = setup.config.rule_version;
    let joint = units.iter().filter(|u| u.is_player_character).count() > 1;
    Ok(BattleState {
        battle_id: setup.battle_id,
        config: setup.config,
        tick: 0,
        units,
        outcome: None,
        terrain: setup.terrain,
        tamed: Vec::new(),
        spatial: SpatialIndex::new(),
        rule_version,
        seed: setup.seed,
        rng: SeededRandom::new(setup.seed),
        command_log: Vec::new(),
        joint,
    })
}

fn validate(participants: &[BattleParticipant]) -> Result<(), BattleError> {
    let mut seen = HashSet::new();
    if !participants.iter().all(|p| seen.insert(p.id.0)) {
        return Err(BattleError::DuplicateUnit);
    }
    let mut players = participants
        .iter()
        .filter(|p| p.is_player_character)
        .peekable();
    if players.peek().is_none() {
        return Err(BattleError::NoPlayerCharacter);
    }
    if players.any(|p| p.side != Side::Allied) {
        return Err(BattleError::PlayerNotAllied);
    }
    if !participants.iter().any(|p| p.side == Side::Hostile) {
        return Err(BattleError::NoOpponent);
    }
    Ok(())
}

/// 아군은 왼쪽, 적은 오른쪽 가장자리 안쪽에 세로로 고르게 놓는다. 한 줄은 `ROWS_PER_COLUMN` 명까지이고
/// 넘치면 안쪽으로 줄을 더한다 (D-053): 같은 줄 안은 간격이 3.5 이상이라 겹치지 않고 경계에서 멀다.
fn place(
    config: &BattleConfig,
    participants: Vec<BattleParticipant>,
    loadout: Option<SkillLoadout>,
    per_unit: PerUnit<'_>,
) -> Result<Vec<Combatant>, BattleError> {
    let PerUnit {
        looks,
        unit_skills,
        unit_levels,
        unit_speeds,
        unit_variants,
        unit_traits,
        unit_combat,
        unit_temper,
        unit_ranges,
        unit_skill_orders,
        army_morale,
        unit_leadership_flee,
        formation,
        loadouts,
        unit_owners,
    } = per_unit;
    let first_player = first_player_of(&participants);
    let count_of = |side: Side| participants.iter().filter(|p| p.side == side).count();
    let (allied, hostile) = (count_of(Side::Allied), count_of(Side::Hostile));
    let (mut next_allied, mut next_hostile) = (0usize, 0usize);
    let formation_positions = allied_formation(config, &participants, formation)?;
    let units = participants
        .into_iter()
        .map(|p| {
            let (edge, inward, index, total) = match p.side {
                Side::Allied => (config.spawn_margin, 1.0, &mut next_allied, allied),
                Side::Hostile => (
                    config.map_width - config.spawn_margin,
                    -1.0,
                    &mut next_hostile,
                    hostile,
                ),
            };
            let (x, y) = slot(config, edge, inward, *index, total);
            *index += 1;
            let (x, y) = formation_positions
                .as_ref()
                .filter(|_| p.side == Side::Allied)
                .and_then(|positions| positions.get(&p.id))
                .map_or((x, y), |at| (at.x, at.y));
            let combat = combat_of(unit_combat, p.id, p.is_player_character, config);
            let temper = temper_of(unit_temper, p.id, config);
            let attack_range = range_of(unit_ranges, p.id, config);
            let flee_scale = flee_scale_of(config, &p, army_morale, unit_leadership_flee);
            let owner = owner_of(&p, unit_owners, first_player);
            Combatant {
                id: p.id,
                side: p.side,
                is_player_character: p.is_player_character,
                stats: p.stats,
                hp: p.hp.min(p.stats.max_hp),
                mp: p.mp.min(p.stats.max_mp),
                tactic: p.tactic,
                policy: AutoPolicy::preset(p.tactic),
                position: Vec2::new(x, y),
                attack_cooldown: 0,
                crit_basis_points: combat.crit_basis_points,
                attack_speed_percent: combat.attack_speed_percent,
                attack_progress: 0,
                cooldowns: Cooldowns::default(),
                guard_ticks: 0,
                guard_defense: GUARD_DEFENSE_BONUS,
                move_target: None,
                tame: p.tame,
                taming_skill: p.taming_skill,
                bounty: p.bounty,
                damage_dealt: 0,
                damage_taken: 0,
                lowest_hp: p.hp.min(p.stats.max_hp),
                counters: BattleCounters::default(),
                loadout: p
                    .is_player_character
                    .then(|| lookup(loadouts, p.id).or(loadout.as_ref()).cloned())
                    .flatten(),
                owner,
                autopilot: false,
                look: lookup(looks, p.id).cloned(),
                withdrawn_at: None,
                morale: MORALE_MAX,
                fleeing: false,
                timidity: temper.timidity,
                provoked: temper.provoked,
                flee_scale,
                unit_skills: lookup(unit_skills, p.id).cloned().unwrap_or_default(),
                charge_primed: false,
                skill_order: skill_order_of(unit_skill_orders, p.id, config),
                variant: lookup(unit_variants, p.id).cloned(),
                traits: unit_traits
                    .iter()
                    .find(|(id, _)| *id == p.id)
                    .map_or_else(TraitEffects::default, |(_, effects)| *effects),
                level: lookup(unit_levels, p.id).copied(),
                speed_percent: speed_of(unit_speeds, p.id),
                attack_range,
            }
        })
        .collect();
    Ok(units)
}

/// 첫 플레이어 캐릭터 (주인이 정해지지 않은 아군의 기본 주인).
fn first_player_of(participants: &[BattleParticipant]) -> Option<EntityId> {
    participants
        .iter()
        .find(|p| p.is_player_character)
        .map(|p| p.id)
}

/// 유닛 ID 로 표에서 값을 찾는다.
fn lookup<T>(table: &[(EntityId, T)], id: EntityId) -> Option<&T> {
    table
        .iter()
        .find(|(unit, _)| *unit == id)
        .map(|(_, value)| value)
}

/// 유닛의 이동 속도 (없으면 기준값).
fn speed_of(unit_speeds: &[(EntityId, u32)], id: EntityId) -> u32 {
    unit_speeds
        .iter()
        .find(|(unit, _)| *unit == id)
        .map_or(SPEED_PERCENT_BASE, |(_, percent)| *percent)
}

/// 유닛의 능력치 전투 입력. 17 이하 규칙은 이 입력을 몰랐으므로 있어도 무시하고, 18 이하는 플레이어만 읽는다
/// (부대 유닛 입력은 19 부터) — 옛 기록 재생 유지.
fn combat_of(
    unit_combat: &[(EntityId, UnitCombat)],
    id: EntityId,
    is_player: bool,
    config: &BattleConfig,
) -> UnitCombat {
    let first_version = if is_player {
        STAT_INPUT_RULE_VERSION
    } else {
        UNIT_STAT_INPUT_RULE_VERSION
    };
    unit_combat
        .iter()
        .find(|(unit, _)| *unit == id)
        .filter(|_| config.rule_version >= first_version)
        .map_or_else(UnitCombat::default, |(_, combat)| *combat)
}

/// 진형이 있으면 아군 시작 위치 표. 진형이 없으면 `None` 이고 옛 자동 배치 그대로다 (결과가 같다).
fn allied_formation(
    config: &BattleConfig,
    participants: &[BattleParticipant],
    formation: &[FormationCell],
) -> Result<Option<HashMap<EntityId, Vec2>>, BattleError> {
    if formation.is_empty() {
        return Ok(None);
    }
    let allied_ids: Vec<EntityId> = participants
        .iter()
        .filter(|p| p.side == Side::Allied)
        .map(|p| p.id)
        .collect();
    Ok(Some(place_allied(config, &allied_ids, formation)?))
}
/// 유닛의 일반 공격 사거리. 23 이하 규칙은 모두 근접이라 입력을 무시하고, 근접 사거리보다 짧은 값은 근접으로 올린다.
fn range_of(unit_ranges: &[(EntityId, f64)], id: EntityId, config: &BattleConfig) -> f64 {
    unit_ranges
        .iter()
        .find(|(unit, _)| *unit == id)
        .filter(|_| config.rule_version >= RANGE_RULE_VERSION)
        .map_or(config.melee_range, |(_, range)| {
            range.max(config.melee_range)
        })
}
/// 유닛의 도주 기질. 19 이하 규칙은 이 입력을 몰랐으므로 있어도 무시한다 (옛 기록 재생 유지).
fn temper_of(unit_temper: &[(EntityId, Temper)], id: EntityId, config: &BattleConfig) -> Temper {
    unit_temper
        .iter()
        .find(|(unit, _)| *unit == id)
        .filter(|_| config.rule_version >= TIMIDITY_RULE_VERSION)
        .map_or_else(Temper::default, |(_, temper)| *temper)
}
/// 진영 안 `index` 번째(0 부터, 진영 전체 `total` 명) 유닛의 `(x, y)`.
fn slot(config: &BattleConfig, edge: f64, inward: f64, index: usize, total: usize) -> (f64, f64) {
    let column = index / ROWS_PER_COLUMN;
    let in_column = (total - column * ROWS_PER_COLUMN).min(ROWS_PER_COLUMN);
    let row = index % ROWS_PER_COLUMN + 1;
    let x = edge + inward * COLUMN_GAP * column as f64;
    (x, config.map_height * row as f64 / (in_column + 1) as f64)
}

/// 아군 비플레이어 유닛의 도주 확률 보정 (부대 사기 보정 × 통솔 보정). 22 미만이거나 적·플레이어면 1이다.
fn flee_scale_of(
    config: &BattleConfig,
    p: &BattleParticipant,
    army_morale: Option<u32>,
    leadership: &[(EntityId, f64)],
) -> f64 {
    if config.rule_version < ALLY_FLEE_RULE_VERSION
        || p.side != Side::Allied
        || p.is_player_character
    {
        return 1.0;
    }
    army_morale_multiplier(army_morale) * leadership_of(leadership, p.id, config)
}

/// 유닛의 통솔 도주 보정 (27 부터, D-162). 입력이 없거나 27 미만이면 1이다.
fn leadership_of(scales: &[(EntityId, f64)], id: EntityId, config: &BattleConfig) -> f64 {
    scales
        .iter()
        .find(|(unit, _)| *unit == id)
        .filter(|_| config.rule_version >= LEADERSHIP_RULE_VERSION)
        .map_or(1.0, |(_, scale)| *scale)
}

/// 유닛의 스킬 사용 순서. 22 이하 규칙은 이 입력을 몰랐으므로 있어도 무시한다 (옛 기록 재생 유지).
fn skill_order_of(
    orders: &[(EntityId, Vec<Ability>)],
    id: EntityId,
    config: &BattleConfig,
) -> Vec<Ability> {
    orders
        .iter()
        .find(|(unit, _)| *unit == id)
        .filter(|_| config.rule_version >= ALLY_SKILL_RULE_VERSION)
        .map(|(_, order)| order.clone())
        .unwrap_or_default()
}

/// 아군 유닛을 거느린 플레이어 캐릭터: 플레이어 캐릭터는 자기 자신, 부대·포획 몬스터는 표에 있는 소유자(없으면 첫 플레이어 캐릭터).
/// 적은 소유자가 없다.
fn owner_of(
    p: &BattleParticipant,
    unit_owners: &[(EntityId, EntityId)],
    first_player: Option<EntityId>,
) -> Option<EntityId> {
    if p.side != Side::Allied {
        return None;
    }
    if p.is_player_character {
        return Some(p.id);
    }
    lookup(unit_owners, p.id).copied().or(first_player)
}
