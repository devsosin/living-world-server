//! 전투 종료 정보: `battle_ended` 이벤트 본문.

use living_world_domain::EntityId;
use living_world_domain::ids::{ItemId, MonsterSpeciesId};
use serde::{Deserialize, Serialize};

use super::id::BattleId;

/// 전투 결과. `type` 으로 구분한다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BattleResult {
    Victory {
        experience: u32,
        gold: u32,
        drops: Vec<ItemId>,
    },
    /// 사망은 없다: 후송·HP 일부 회복·부상·경험치 감소 (비율은 0.0..=1.0).
    Defeat {
        hp_recovery_ratio: f64,
        experience_loss_ratio: f64,
        injured_units: Vec<EntityId>,
    },
    /// 플레이어가 가장자리로 이탈. 보상 없음.
    Fled,
    /// 틱 상한에서 동률. 보상 없음.
    Draw,
}

/// 전투 중 포획에 성공한 개체. 편입(슬롯 8 · 방생·교체 선택)은 별도 흐름(server#9)이다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TamedInfo {
    /// 포획 개체의 고유 ID (대상 몬스터의 전투 참가자 ID).
    pub id: EntityId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub species: Option<MonsterSpeciesId>,
    /// 포획 시점의 HP.
    pub hp: u32,
    pub max_hp: u32,
}

/// `battle_ended` 본문. 월드 이벤트라 `state_version` 이 오른다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BattleEndInfo {
    pub battle_id: BattleId,
    /// 마지막으로 진행된 전투 틱.
    pub tick: u32,
    pub result: BattleResult,
    /// 이 전투에서 포획한 개체. 결과가 승리가 아니어도 남는다. 없으면 생략한다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tamed: Vec<TamedInfo>,
}
