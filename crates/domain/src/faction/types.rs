//! 세력과 자원 타입. 자원은 부호 없는 정수라 음수가 될 수 없다.

use serde::{Deserialize, Serialize};

use super::constants::{DEFAULT_TROOPS_CAP, FACTION_FOOD_MAX};
use super::errors::FactionError;
use crate::ids::FactionId;

/// 세력 사이 외교 상태.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Diplomacy {
    Peace,
    Tension,
    War,
}

/// 상대 세력과의 외교 상태 한 건.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiplomacyEntry {
    pub with: FactionId,
    pub state: Diplomacy,
}

/// 세력 자원 (D-008: 식량·병력 두 가지).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactionResources {
    pub food: u32,
    pub troops: u32,
}

impl FactionResources {
    /// 식량을 쓴다. 모자라면 아무것도 바꾸지 않고 오류.
    ///
    /// # Errors
    /// 보유량보다 많이 쓰려 하면 `NotEnoughFood`.
    pub fn spend_food(&mut self, amount: u32) -> Result<(), FactionError> {
        self.food = self
            .food
            .checked_sub(amount)
            .ok_or(FactionError::NotEnoughFood {
                need: amount,
                have: self.food,
            })?;
        Ok(())
    }

    /// 식량을 더한다 (상한에서 멈춘다).
    pub fn add_food(&mut self, amount: u32) {
        self.food = self.food.saturating_add(amount).min(FACTION_FOOD_MAX);
    }

    /// 병력을 잃는다. 모자라면 아무것도 바꾸지 않고 오류.
    ///
    /// # Errors
    /// 보유 병력보다 많이 잃으려 하면 `NotEnoughTroops`.
    pub fn lose_troops(&mut self, amount: u32) -> Result<(), FactionError> {
        self.troops = self
            .troops
            .checked_sub(amount)
            .ok_or(FactionError::NotEnoughTroops {
                need: amount,
                have: self.troops,
            })?;
        Ok(())
    }
}

/// 세력 (왕국, 오크 부족, 상인 연합 등).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Faction {
    pub id: FactionId,
    pub name: String,
    pub resources: FactionResources,
    /// 병력 상한. 생략하면 `DEFAULT_TROOPS_CAP`.
    #[serde(default = "default_troops_cap")]
    pub troops_cap: u32,
    #[serde(default)]
    pub diplomacy: Vec<DiplomacyEntry>,
}

impl Faction {
    /// 병력 모집. 상한까지만 늘리고 실제로 늘어난 수를 돌려준다.
    pub fn recruit(&mut self, amount: u32) -> u32 {
        let room = self.troops_cap.saturating_sub(self.resources.troops);
        let added = amount.min(room);
        self.resources.troops += added;
        added
    }

    /// 상대 세력과의 외교 상태. 기록이 없으면 `None`.
    pub fn diplomacy_with(&self, other: &FactionId) -> Option<Diplomacy> {
        self.diplomacy
            .iter()
            .find(|entry| &entry.with == other)
            .map(|entry| entry.state)
    }

    /// 불변 조건: 병력이 상한을 넘지 않는다.
    ///
    /// # Errors
    /// 병력이 상한보다 크면 `TroopsOverCap`.
    pub fn check(&self) -> Result<(), FactionError> {
        if self.resources.troops > self.troops_cap {
            return Err(FactionError::TroopsOverCap {
                troops: self.resources.troops,
                cap: self.troops_cap,
            });
        }
        Ok(())
    }
}

fn default_troops_cap() -> u32 {
    DEFAULT_TROOPS_CAP
}
