//! 전투 상태와 시작.

use std::collections::HashSet;

use living_world_domain::EntityId;
use living_world_domain::stats::Stats;
use living_world_domain::unit::Tactic;

use super::config::BattleConfig;
use super::constants::{GUARD_DEFENSE_BONUS, MORALE_MAX, RULE_VERSION};
use super::errors::BattleError;
use super::geometry::Vec2;
use super::input::BattleCommand;
use super::outcome::BattleOutcome;
use super::policy::AutoPolicy;
use super::skills::Cooldowns;
use super::types::{BattleId, BattleParticipant, BattleSetup, Bounty, Side, Tick};
use crate::capture::{TameProfile, TamedMonster};
use crate::random::SeededRandom;

/// 전투 중인 유닛 하나.
#[derive(Debug, Clone, PartialEq)]
pub struct Combatant {
    pub id: EntityId,
    pub side: Side,
    pub is_player_character: bool,
    pub stats: Stats,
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
    /// 이동 입력의 목표. 있으면 도착 전까지 자동 이동을 대체한다.
    pub move_target: Option<Vec2>,
    pub tame: Option<TameProfile>,
    pub taming_skill: u32,
    pub bounty: Bounty,
    /// 지금까지 준 피해 합.
    pub damage_dealt: u32,
    /// 지금까지 받은 피해 합.
    pub damage_taken: u32,
    /// 가장자리로 이탈한 틱. 있으면 전투를 떠난 유닛이다 (HP 는 그 시점 그대로).
    /// 사기 (0~1, 시작 1). 받은 피해·아군 쓰러짐·이탈로 줄고 천천히 회복한다 (`rules::war` 의 사기와 별개).
    pub morale: f64,
    /// 도주 중인지. 한 번 시작하면 가장자리로 이동하고 공격하지 않으며 표적은 된다.
    pub fleeing: bool,
    pub withdrawn_at: Option<Tick>,
}

impl Combatant {
    /// 방패 방어 같은 지속 효과를 반영한 능력치.
    pub fn effective_stats(&self) -> Stats {
        let mut stats = self.stats;
        if self.guard_ticks > 0 {
            stats.defense = stats.defense.saturating_add(GUARD_DEFENSE_BONUS);
        }
        stats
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
    /// 자동 조종 중인가 (접속이 끊긴 전투). 켜져 있으면 플레이어 캐릭터가 스킬·테이밍을 자동으로 쓴다.
    pub autopilot: bool,
    pub(super) tamed: Vec<TamedMonster>,
    pub(super) rule_version: u32,
    pub(super) seed: u64,
    pub(super) rng: SeededRandom,
    pub(super) command_log: Vec<(Tick, BattleCommand)>,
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

    /// 지금까지 적용된 `(틱, 명령)` 로그.
    pub fn command_log(&self) -> &[(Tick, BattleCommand)] {
        &self.command_log
    }

    /// 이 전투에서 포획한 개체 (전투에서는 빠진 상태). 전투가 끝나도 남는다.
    pub fn tamed(&self) -> &[TamedMonster] {
        &self.tamed
    }

    pub fn is_finished(&self) -> bool {
        self.outcome.is_some()
    }
}

/// 참가자를 검증하고 진영별 시작 위치에 놓아 전투를 시작한다.
pub fn start_battle(setup: BattleSetup) -> Result<BattleState, BattleError> {
    validate(&setup.participants)?;
    let units = place(&setup.config, setup.participants);
    Ok(BattleState {
        battle_id: setup.battle_id,
        config: setup.config,
        tick: 0,
        units,
        outcome: None,
        autopilot: false,
        tamed: Vec::new(),
        rule_version: RULE_VERSION,
        seed: setup.seed,
        rng: SeededRandom::new(setup.seed),
        command_log: Vec::new(),
    })
}

fn validate(participants: &[BattleParticipant]) -> Result<(), BattleError> {
    let mut seen = HashSet::new();
    if !participants.iter().all(|p| seen.insert(p.id.0)) {
        return Err(BattleError::DuplicateUnit);
    }
    let mut players = participants.iter().filter(|p| p.is_player_character);
    let player = players.next().ok_or(BattleError::NoPlayerCharacter)?;
    if players.next().is_some() {
        return Err(BattleError::MultiplePlayerCharacters);
    }
    if player.side != Side::Allied {
        return Err(BattleError::PlayerNotAllied);
    }
    if !participants.iter().any(|p| p.side == Side::Hostile) {
        return Err(BattleError::NoOpponent);
    }
    Ok(())
}

/// 아군은 왼쪽, 적은 오른쪽 가장자리 안쪽에 세로로 고르게 놓는다.
fn place(config: &BattleConfig, participants: Vec<BattleParticipant>) -> Vec<Combatant> {
    let count_of = |side: Side| participants.iter().filter(|p| p.side == side).count();
    let (allied, hostile) = (count_of(Side::Allied), count_of(Side::Hostile));
    let (mut next_allied, mut next_hostile) = (0usize, 0usize);
    participants
        .into_iter()
        .map(|p| {
            let (x, index, total) = match p.side {
                Side::Allied => (config.spawn_margin, &mut next_allied, allied),
                Side::Hostile => (
                    config.map_width - config.spawn_margin,
                    &mut next_hostile,
                    hostile,
                ),
            };
            *index += 1;
            let y = config.map_height * *index as f64 / (total + 1) as f64;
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
                cooldowns: Cooldowns::default(),
                guard_ticks: 0,
                move_target: None,
                tame: p.tame,
                taming_skill: p.taming_skill,
                bounty: p.bounty,
                damage_dealt: 0,
                damage_taken: 0,
                withdrawn_at: None,
                morale: MORALE_MAX,
                fleeing: false,
            }
        })
        .collect()
}
