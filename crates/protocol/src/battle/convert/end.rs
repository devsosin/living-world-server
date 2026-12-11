//! 종료 결과와 포획 개체 변환.

use living_world_rules::battle as rules;
use living_world_rules::capture::TamedMonster;

use super::super::end::{BattleEndInfo, BattleResult, TamedInfo};

impl From<&rules::BattleOutcome> for BattleResult {
    fn from(outcome: &rules::BattleOutcome) -> BattleResult {
        match outcome {
            rules::BattleOutcome::Victory(reward) => BattleResult::Victory {
                experience: reward.experience,
                gold: reward.gold,
                drops: reward.drops.clone(),
            },
            rules::BattleOutcome::Defeat(penalty) => BattleResult::Defeat {
                hp_recovery_ratio: penalty.hp_recovery_ratio,
                experience_loss_ratio: penalty.experience_loss_ratio,
                injured_units: penalty.injured_units.clone(),
            },
            rules::BattleOutcome::Fled => BattleResult::Fled,
            rules::BattleOutcome::Draw => BattleResult::Draw,
        }
    }
}

impl From<&TamedMonster> for TamedInfo {
    fn from(monster: &TamedMonster) -> TamedInfo {
        TamedInfo {
            id: monster.id,
            species: monster.species.clone(),
            hp: monster.hp,
            max_hp: monster.stats.max_hp,
        }
    }
}

impl BattleEndInfo {
    /// 종료 틱 결과에서 만든다. 끝나지 않은 틱이면 `None`. `tamed` 는 전투에서 포획한 개체
    /// (`BattleState::tamed()`): 승리가 아니어도 포획한 개체는 남는다.
    pub fn from_tick(
        battle_id: rules::BattleId,
        result: &rules::TickResult,
        tamed: &[TamedMonster],
    ) -> Option<BattleEndInfo> {
        result.outcome.as_ref().map(|outcome| BattleEndInfo {
            battle_id: battle_id.into(),
            tick: result.tick,
            result: outcome.into(),
            tamed: tamed.iter().map(TamedInfo::from).collect(),
        })
    }
}
