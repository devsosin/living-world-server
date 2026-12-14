//! 국경전 타입: 병종·분대·편·전쟁 상태·명령.

use living_world_domain::ids::FactionId;
use living_world_domain::map::Terrain;
use serde::{Deserialize, Serialize};

use super::constants::{FRONT_START, MORALE_MAX};

/// 병종 3종: 보병 > 기병 > 궁병 > 보병.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitClass {
    Infantry,
    Archer,
    Cavalry,
}

/// 분대: 같은 병종 병력의 집계 단위.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Squad {
    pub id: u32,
    pub class: UnitClass,
    pub troops: u32,
    /// 사기 0~100.
    pub morale: u32,
    /// 보급이 닿는지 (끊기면 전력과 사기가 떨어진다).
    pub supplied: bool,
    /// 무너져 전열에서 빠졌는지 (남은 병력은 후퇴한 것으로 본다).
    pub routed: bool,
}

impl Squad {
    /// 보급이 닿고 사기가 가득한 새 분대.
    pub fn new(id: u32, class: UnitClass, troops: u32) -> Squad {
        Squad {
            id,
            class,
            troops,
            morale: MORALE_MAX,
            supplied: true,
            routed: false,
        }
    }

    /// 싸울 수 있는지.
    pub fn is_active(&self) -> bool {
        !self.routed && self.troops > 0
    }
}

/// 전쟁의 한 편.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarSide {
    pub faction: FactionId,
    pub squads: Vec<Squad>,
    /// 이 전쟁에서 누적한 손실.
    pub losses: u32,
}

impl WarSide {
    pub fn new(faction: FactionId, squads: Vec<Squad>) -> WarSide {
        WarSide {
            faction,
            squads,
            losses: 0,
        }
    }

    /// 싸울 수 있는 병력.
    pub fn active_troops(&self) -> u32 {
        self.squads
            .iter()
            .filter(|squad| squad.is_active())
            .map(|squad| squad.troops)
            .sum()
    }

    /// 무너져 빠진 분대의 남은 병력 (엔진이 세력에 돌려보낸다).
    pub fn routed_troops(&self) -> u32 {
        self.squads
            .iter()
            .filter(|squad| squad.routed)
            .map(|squad| squad.troops)
            .sum()
    }

    /// 병력 가중 평균 사기 (싸울 병력이 없으면 0).
    pub fn morale(&self) -> u32 {
        let total = u64::from(self.active_troops());
        if total == 0 {
            return 0;
        }
        let weighted: u64 = self
            .squads
            .iter()
            .filter(|squad| squad.is_active())
            .map(|squad| u64::from(squad.troops) * u64::from(squad.morale))
            .sum();
        u32::try_from(weighted / total).unwrap_or(MORALE_MAX)
    }

    /// 보급선 차단 / 복구 (사건이 건다).
    pub fn set_supplied(&mut self, supplied: bool) {
        for squad in &mut self.squads {
            squad.supplied = supplied;
        }
    }

    /// 지원군 도착 (사건이 건다).
    pub fn reinforce(&mut self, squad: Squad) {
        self.squads.push(squad);
    }
}

/// 전쟁 결과.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarOutcome {
    /// 방어 성공: 공격측이 물러나거나 무너졌다.
    DefenseHeld,
    /// 점령: 전선이 방어측 거점까지 밀렸다.
    Occupied,
    /// 휴전: 단계 상한이거나 양쪽이 합의했다.
    Truce,
}

/// 편의 태세.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stance {
    /// 기본.
    #[default]
    Hold,
    /// 강공: 전력과 받는 손실이 함께 는다.
    Press,
    /// 후퇴: 이 단계에 추격 손실을 입고 전쟁이 끝난다.
    Retreat,
    /// 휴전 제안: 양쪽이 모두 내면 휴전으로 끝난다.
    Truce,
}

/// 한 편의 단계 명령.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SideOrders {
    pub stance: Stance,
    /// 플레이어 개입 전력 보정(%, `MAX_BOOST_PERCENT` 까지).
    pub boost_percent: u32,
}

/// 한 단계의 명령 (공격측, 방어측).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WarOrders {
    pub attacker: SideOrders,
    pub defender: SideOrders,
}

/// 전쟁 상태: 단계마다 새 값이 나온다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarState {
    /// 지금까지 해결한 단계 수.
    pub phase: u32,
    /// 전선 위치 (천분율 0~1000).
    pub front: i64,
    /// 방어측이 선 지형.
    pub terrain: Terrain,
    pub attacker: WarSide,
    pub defender: WarSide,
    /// 끝났다면 결과.
    pub outcome: Option<WarOutcome>,
}

impl WarState {
    /// 전선이 가운데인 새 전쟁.
    pub fn new(attacker: WarSide, defender: WarSide, terrain: Terrain) -> WarState {
        WarState {
            phase: 0,
            front: FRONT_START,
            terrain,
            attacker,
            defender,
            outcome: None,
        }
    }

    pub fn is_over(&self) -> bool {
        self.outcome.is_some()
    }
}
