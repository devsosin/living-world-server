//! 보류 중인 포획 개체: 부대가 가득 차 편입하지 못한 채 방생·교체 선택을 기다린다.

use serde::{Deserialize, Serialize};

use super::constants::PENDING_LIMIT;
use super::types::Unit;
use crate::EntityId;

/// 편입을 기다리는 포획 개체 목록. 슬롯을 쓰지 않으며 고유 ID 를 유지한다 (DOC-2).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PendingTamed {
    units: Vec<Unit>,
}

impl PendingTamed {
    /// 비어 있는 보류 목록.
    pub fn empty() -> PendingTamed {
        PendingTamed::default()
    }

    /// 보류 중인 개체 (포획 순서).
    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    pub fn is_empty(&self) -> bool {
        self.units.is_empty()
    }

    pub fn contains(&self, id: EntityId) -> bool {
        self.units.iter().any(|unit| unit.id == id)
    }

    pub fn get(&self, id: EntityId) -> Option<&Unit> {
        self.units.iter().find(|unit| unit.id == id)
    }

    /// 개체를 보류한다. 같은 ID 가 이미 있으면 돌려준다. 상한(`PENDING_LIMIT`)을 넘으면
    /// 가장 오래된 개체를 목록에서 빼 `Ok(Some(..))` 로 돌려준다 (자동 방생 대상).
    pub fn hold(&mut self, unit: Unit) -> Result<Option<Unit>, Box<Unit>> {
        if self.contains(unit.id) {
            return Err(Box::new(unit));
        }
        self.units.push(unit);
        if self.units.len() > PENDING_LIMIT {
            return Ok(Some(self.units.remove(0)));
        }
        Ok(None)
    }

    /// 개체를 꺼낸다.
    pub fn take(&mut self, id: EntityId) -> Option<Unit> {
        let index = self.units.iter().position(|unit| unit.id == id)?;
        Some(self.units.remove(index))
    }
}
