//! 전투 종료 정보: `battle_ended` 이벤트 본문.

use living_world_domain::EntityId;
use living_world_domain::ids::{ItemId, MonsterSpeciesId};
use living_world_domain::monster::Variant;
use serde::{Deserialize, Serialize};

use super::id::{BattleId, BattleSide};
use super::start::BattlePlace;

/// 전투 결과. `type` 으로 구분한다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BattleResult {
    /// `experience` 는 일반 풀과 보스 처치 경험치의 합이다. 보스 방이 아니면 `boss_experience` 는 0 이고 생략한다.
    Victory {
        experience: u32,
        /// `experience` 중 던전 보스 처치 경험치 (보스 풀, D-093). 클라이언트는 그대로 그리면 된다.
        #[serde(default, skip_serializing_if = "is_zero")]
        boss_experience: u32,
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
    /// 개체 변이 (D-045). 일반 개체(옛 저장본)는 생략한다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub variant: Option<Variant>,
}

/// 유닛 한 명의 전투 기록. 전투가 끝날 때 `battle_ended` 와 함께 낸다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnitRecordInfo {
    pub id: EntityId,
    pub side: BattleSide,
    /// 전투 중 준 피해 합.
    pub damage_dealt: u32,
    /// 전투 중 받은 피해 합.
    pub damage_taken: u32,
    /// 부상 여부. 패배하면 이탈하지 않은 부대 유닛이 `injured_units` 와 같이 부상이다.
    pub injured: bool,
    /// 가장자리로 이탈해 전투를 떠났는지.
    pub withdrawn: bool,
    /// 이탈한 전투 틱. 이탈하지 않았으면 생략한다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub withdrawn_tick: Option<u32>,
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
    /// 유닛별 전투 기록 (포획으로 빠진 유닛은 없다). 없으면 생략한다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unit_records: Vec<UnitRecordInfo>,
    /// 전투가 벌어진 월드 좌표·지역. 월드 엔진이 이벤트를 확정할 때 채운다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<BattlePlace>,
    /// 다시 보기 기록이 저장됐는지 (`GET /api/battles/{battle_id}/replay`). 저장에 실패했거나 옛 이벤트면 생략한다 (= false).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub replay_available: bool,
    /// 공동 전투의 분배 요약 (D-189): 기여도 표시와 내 몫. 단독 전투면 생략한다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub party: Option<PartyEndInfo>,
}

/// 공동 전투 결과의 분배 요약. 기여도는 보여 주기만 하고 몫을 정하지 않는다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartyEndInfo {
    /// 경험치를 나눌 때 센 인원: 멤버와 출전한 포획 몬스터 (D-055 배수의 n).
    pub sharers: u32,
    /// 멤버별 기여도 (전투에 든 순서).
    pub contributions: Vec<ContributionInfo>,
    /// 받는 쪽 캐릭터가 실제로 받은 몫. 승리가 아니거나 참가 조건을 채우지 못했으면 생략한다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub my_reward: Option<MyReward>,
}

/// 멤버 한 명의 기여도.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContributionInfo {
    pub character: u64,
    pub damage_dealt: u32,
    pub damage_taken: u32,
    /// 참가 조건(전투 시간의 20% 이상 접속, 피해·치유·피격 기록)을 채웠는가: 못 채우면 몫이 없다.
    pub participated: bool,
}

/// 한 캐릭터가 받은 승리 보상.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MyReward {
    pub experience: u64,
    pub gold: u32,
    pub drops: Vec<ItemId>,
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}
