//! Chief 정책 타입: 행동, 정책 입력(월드 요약), 결정, 행동 효과. AI 제안도 `ChiefAction` 으로 들어온다.

use living_world_domain::faction::{Diplomacy, Faction};
use living_world_domain::ids::FactionId;
use living_world_domain::territory::Territory;
use serde::{Deserialize, Serialize};

/// 세력의 기질: 효용 가산점을 정한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Temperament {
    /// 굶주리면 정찰·약탈에 나선다 (오크).
    Raider,
    /// 위험이 오르면 방어 병력을 모은다 (왕국).
    Defender,
    /// 교역로가 막히면 보급을 의뢰한다 (상인 연합).
    Trader,
}

impl Temperament {
    /// 입력 요약·기록에 쓰는 안정된 이름.
    pub fn as_str(self) -> &'static str {
        match self {
            Temperament::Raider => "raider",
            Temperament::Defender => "defender",
            Temperament::Trader => "trader",
        }
    }
}

/// 보급의 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupplyKind {
    /// 식량을 들여온다.
    Food,
    /// 병력을 모집한다 (방어 모집).
    Troops,
}

/// 세력이 한 번에 고를 수 있는 행동.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum ChiefAction {
    Scout { target: FactionId },
    Attack { target: FactionId },
    Supply { kind: SupplyKind },
    Negotiate { target: FactionId },
    Wait,
}

/// 정책이 보는 월드 요약. 엔진이 Chief 가 알 수 있는 정보만 채운다.
#[derive(Debug, Clone, Copy)]
pub struct ChiefWorld<'a> {
    /// 모든 세력 (고르는 세력 자신 포함).
    pub factions: &'a [Faction],
    pub territories: &'a [Territory],
    /// 이 세력 영토 주변의 위험도 (0~100).
    pub risk: u8,
    /// 이 세력의 교역로가 막혔는지.
    pub trade_blocked: bool,
}

/// 외교 상태 변화 한 건.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiplomacyChange {
    pub with: FactionId,
    pub to: Diplomacy,
}

/// 행동을 확정할 때 엔진이 적용할 자원·외교 변화.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActionEffect {
    pub food_cost: u32,
    pub troops_cost: u32,
    pub food_gain: u32,
    /// 병력 증가 (상한을 넘지 않게 이미 잘렸다).
    pub troops_gain: u32,
    pub diplomacy: Option<DiplomacyChange>,
}

/// 정책의 결정: 행동, 효과, 효용(밀리).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChiefDecision {
    pub action: ChiefAction,
    pub effect: ActionEffect,
    pub utility: i64,
}
