//! 영토 타입. 영토는 지역 하나당 하나다.

use serde::{Deserialize, Serialize};

use super::constants::STABILITY_MAX;
use super::errors::TerritoryError;
use crate::ids::{FactionId, RegionId};

/// 지역 하나의 통제 상태.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Territory {
    pub region: RegionId,
    /// 통제 세력.
    pub controller: FactionId,
    /// 안정도 (0~100).
    pub stability: u8,
    /// 분쟁 중인지.
    pub contested: bool,
    /// 주둔 병력 (경비병 유무가 위험도 보정에 쓰인다).
    pub garrison: u32,
}

impl Territory {
    /// 통제권을 넘긴다. 분쟁은 끝나고 주둔 병력은 비운다 (새 통제자가 채운다).
    pub fn transfer(&mut self, to: FactionId) {
        self.controller = to;
        self.contested = false;
        self.garrison = 0;
    }

    /// 경비병이 있는지.
    pub fn has_guards(&self) -> bool {
        self.garrison > 0
    }

    /// 안정도를 바꾼다 (0~100 으로 자른다).
    pub fn shift_stability(&mut self, delta: i32) {
        let next = (i32::from(self.stability) + delta).clamp(0, i32::from(STABILITY_MAX));
        self.stability = u8::try_from(next).unwrap_or(STABILITY_MAX);
    }

    /// 주둔 병력을 뺀다. 모자라면 아무것도 바꾸지 않고 오류.
    ///
    /// # Errors
    /// 주둔 병력보다 많이 빼려 하면 `NotEnoughGarrison`.
    pub fn lose_garrison(&mut self, amount: u32) -> Result<(), TerritoryError> {
        self.garrison =
            self.garrison
                .checked_sub(amount)
                .ok_or(TerritoryError::NotEnoughGarrison {
                    need: amount,
                    have: self.garrison,
                })?;
        Ok(())
    }

    /// 불변 조건: 안정도 0~100.
    ///
    /// # Errors
    /// 범위를 벗어나면 `StabilityOutOfRange`.
    pub fn check(&self) -> Result<(), TerritoryError> {
        if self.stability > STABILITY_MAX {
            return Err(TerritoryError::StabilityOutOfRange(self.stability));
        }
        Ok(())
    }
}
