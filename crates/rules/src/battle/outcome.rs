//! 종료 판정과 결과: 승리·패배·도주·무승부, 보상, 패배 처리.

use std::collections::HashSet;

use living_world_domain::EntityId;
use living_world_domain::ids::ItemId;

use super::constants::{DEFEAT_EXPERIENCE_LOSS_RATIO, DEFEAT_HP_RECOVERY_RATIO, HP_RATIO_EPSILON};
use super::state::{BattleState, Combatant};
use super::types::{BattleId, Side};

/// 승리 보상.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BattleReward {
    pub experience: u32,
    /// `experience` 중 보스 처치 경험치 몫 (보스 풀, D-093). 보스가 없으면 0.
    pub boss_experience: u32,
    pub gold: u32,
    pub drops: Vec<ItemId>,
}

/// 패배 처리 지시. 사망은 없다: 성문 후송, HP 일부 회복, 부대 부상, 경험치 감소.
#[derive(Debug, Clone, PartialEq)]
pub struct DefeatPenalty {
    pub hp_recovery_ratio: f64,
    pub experience_loss_ratio: f64,
    /// 부상 상태가 되는 부대 유닛 (플레이어 캐릭터와 이탈한 유닛 제외).
    pub injured_units: Vec<EntityId>,
}

/// 전투 결과.
#[derive(Debug, Clone, PartialEq)]
pub enum BattleOutcome {
    Victory(BattleReward),
    Defeat(DefeatPenalty),
    /// 플레이어가 가장자리로 이탈. 부대 동반, 보상 없음.
    Fled,
    /// 틱 상한에서 동률. 보상 없음.
    Draw,
}

/// 전투 ID 당 한 번만 보상을 내주는 장부. 엔진이 영속화해 둔다.
#[derive(Debug, Clone, Default)]
pub struct RewardLedger {
    paid: HashSet<BattleId>,
}

impl RewardLedger {
    /// 지급한 전투 ID (작은 것부터, 영속용).
    pub fn paid(&self) -> Vec<BattleId> {
        let mut ids: Vec<BattleId> = self.paid.iter().copied().collect();
        ids.sort();
        ids
    }

    /// 저장한 전투 ID 로 장부를 되살린다.
    pub fn from_paid(ids: impl IntoIterator<Item = BattleId>) -> RewardLedger {
        RewardLedger {
            paid: ids.into_iter().collect(),
        }
    }

    /// 승리 결과면 처음 한 번만 보상을 돌려준다.
    pub fn claim(&mut self, battle_id: BattleId, outcome: &BattleOutcome) -> Option<BattleReward> {
        let BattleOutcome::Victory(reward) = outcome else {
            return None;
        };
        self.paid.insert(battle_id).then(|| reward.clone())
    }
}

/// 틱을 처리한 뒤의 종료 판정. 끝나지 않았으면 `None`.
pub(super) fn judge(state: &BattleState) -> Option<BattleOutcome> {
    if state.joint {
        return judge_joint(state);
    }
    let player = state.units.iter().find(|u| u.is_player_character)?;
    if !player.is_alive() {
        return Some(defeat(state));
    }
    if !state
        .units
        .iter()
        .any(|u| u.side == Side::Hostile && u.is_active())
    {
        return Some(victory(state));
    }
    if state.config.in_flee_zone(player.position) {
        return Some(BattleOutcome::Fled);
    }
    (state.tick >= state.config.max_ticks).then(|| judge_at_cap(state))
}

/// 공동 전투(플레이어 캐릭터가 여럿)의 판정. 순서는 하나뿐일 때와 같다: 모든 플레이어 캐릭터가 쓰러지면 패배,
/// 적이 남지 않으면 승리, 남은 플레이어가 모두 도주 구역으로 떠났으면 도주, 틱 상한. 한 사람이 떠나거나 쓰러져도 나머지는 계속 싸운다.
fn judge_joint(state: &BattleState) -> Option<BattleOutcome> {
    let mut players = state.units.iter().filter(|u| u.is_player_character);
    if !players.clone().any(Combatant::is_alive) {
        return Some(defeat(state));
    }
    if !state
        .units
        .iter()
        .any(|u| u.side == Side::Hostile && u.is_active())
    {
        return Some(victory(state));
    }
    if !players.any(Combatant::is_active) {
        return Some(BattleOutcome::Fled);
    }
    (state.tick >= state.config.max_ticks).then(|| judge_at_cap(state))
}

/// 틱 상한: 양 진영 남은 HP 비율 합이 높은 쪽, 같으면 무승부.
fn judge_at_cap(state: &BattleState) -> BattleOutcome {
    let allied = hp_ratio_sum(&state.units, Side::Allied);
    let hostile = hp_ratio_sum(&state.units, Side::Hostile);
    if (allied - hostile).abs() <= HP_RATIO_EPSILON {
        BattleOutcome::Draw
    } else if allied > hostile {
        victory(state)
    } else {
        defeat(state)
    }
}

fn hp_ratio_sum(units: &[Combatant], side: Side) -> f64 {
    units
        .iter()
        .filter(|u| u.side == side && !u.is_withdrawn())
        .map(Combatant::hp_ratio)
        .sum()
}

/// 적의 보상 합: 쓰러뜨린 적은 전액(드롭 포함), 이탈한 적은 준 피해 비율만큼 경험치·골드만 낸다 (D-016).
/// 틱 상한에서 살아 있는 적은 제외.
fn victory(state: &BattleState) -> BattleOutcome {
    let mut reward = BattleReward::default();
    for unit in state.units.iter().filter(|u| u.side == Side::Hostile) {
        if !unit.is_alive() && !unit.is_withdrawn() {
            reward.experience += unit.bounty.experience;
            if unit.bounty.boss {
                reward.boss_experience += unit.bounty.experience;
            }
            reward.gold += unit.bounty.gold;
            reward.drops.extend(unit.bounty.drops.iter().cloned());
        } else if unit.is_withdrawn() {
            let share = unit.damage_share();
            let partial = scaled(unit.bounty.experience, share);
            reward.experience += partial;
            if unit.bounty.boss {
                reward.boss_experience += partial;
            }
            reward.gold += scaled(unit.bounty.gold, share);
        }
    }
    BattleOutcome::Victory(reward)
}

/// `amount` 의 `share`(0~1) 만큼, 내림.
fn scaled(amount: u32, share: f64) -> u32 {
    (f64::from(amount) * share).floor() as u32
}

fn defeat(state: &BattleState) -> BattleOutcome {
    let injured_units = state
        .units
        .iter()
        .filter(|u| u.side == Side::Allied && !u.is_player_character && !u.is_withdrawn())
        .map(|u| u.id)
        .collect();
    BattleOutcome::Defeat(DefeatPenalty {
        hp_recovery_ratio: DEFEAT_HP_RECOVERY_RATIO,
        experience_loss_ratio: DEFEAT_EXPERIENCE_LOSS_RATIO,
        injured_units,
    })
}

/// 패배 뒤 경험치: 감소율만큼 줄이되 현재 레벨의 시작 경험치 아래로는 내려가지 않는다.
pub fn experience_after_defeat(experience: u32, level_floor: u32, loss_ratio: f64) -> u32 {
    let lost = (f64::from(experience) * loss_ratio).floor() as u32;
    experience
        .saturating_sub(lost)
        .max(level_floor.min(experience))
}
