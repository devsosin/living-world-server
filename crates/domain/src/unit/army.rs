//! 부대: 슬롯 상한과 편입 규칙.

use serde::{Deserialize, Serialize};

use super::constants::{ARMY_SLOT_LIMIT, ARMY_SLOT_MAX};
use super::errors::ArmyError;
use super::slots::slot_cap;
use super::types::Unit;
use crate::EntityId;

/// 부대. 용병·사병·포획 몬스터 모두 1칸을 쓰며, 시작은 0명이다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "ArmyData")]
pub struct Army {
    units: Vec<Unit>,
    /// 지금 슬롯 상한. 저장하지 않고 플레이어 레벨에서 다시 구한다 (`set_level`).
    #[serde(skip)]
    cap: usize,
}

impl Army {
    /// 빈 부대 (솔로 시작).
    pub fn empty() -> Army {
        Army {
            units: Vec::new(),
            cap: ARMY_SLOT_LIMIT,
        }
    }

    /// 편성된 유닛.
    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    /// 쓰는 슬롯 수.
    pub fn used_slots(&self) -> usize {
        self.units.len()
    }

    /// 슬롯 상한 (레벨이 정한다, D-034 A). 레벨을 알려 주기 전에는 기본 8 이다.
    pub fn capacity(&self) -> usize {
        self.cap
    }

    /// 플레이어 레벨로 슬롯 상한을 맞춘다. 이미 상한보다 많은 유닛이 있어도 빼지 않는다.
    pub fn set_level(&mut self, level: u32) {
        self.cap = slot_cap(level);
    }

    /// 이 ID 의 유닛이 편성돼 있는가.
    pub fn contains(&self, id: EntityId) -> bool {
        self.units.iter().any(|unit| unit.id == id)
    }

    /// 편성된 유닛 하나 (없으면 `None`).
    pub fn get(&self, id: EntityId) -> Option<&Unit> {
        self.units.iter().find(|unit| unit.id == id)
    }

    /// 편성된 유닛의 HP·상태를 바꾸려고 빌린다. 식별자(ID)는 바꿀 수 없다고 약속한다: 호출자는 `id` 를 건드리지 않는다.
    pub fn get_mut(&mut self, id: EntityId) -> Option<&mut Unit> {
        self.units.iter_mut().find(|unit| unit.id == id)
    }

    /// 유닛을 부대에서 뺀다 (방생·교체). 없으면 `None`.
    pub fn remove(&mut self, id: EntityId) -> Option<Unit> {
        let index = self.units.iter().position(|unit| unit.id == id)?;
        Some(self.units.remove(index))
    }

    /// 유닛을 편입한다.
    ///
    /// # Errors
    /// 슬롯이 가득 차면 `ArmyError::Full`(유닛을 돌려줌), ID 가 겹치면 `DuplicateUnit`.
    pub fn try_add(&mut self, unit: Unit) -> Result<(), ArmyError> {
        if self.units.iter().any(|existing| existing.id == unit.id) {
            return Err(ArmyError::DuplicateUnit(unit.id));
        }
        if self.units.len() >= self.cap {
            return Err(ArmyError::Full(Box::new(unit)));
        }
        self.units.push(unit);
        Ok(())
    }
}

impl TryFrom<ArmyData> for Army {
    type Error = ArmyError;

    fn try_from(data: ArmyData) -> Result<Army, ArmyError> {
        let mut army = Army::empty();
        // 저장본은 그때의 레벨로 늘어난 상한까지 받는다: 엔진이 불러온 뒤 `set_level` 로 맞춘다.
        army.cap = ARMY_SLOT_MAX;
        for unit in data.units {
            army.try_add(unit)?;
        }
        army.cap = ARMY_SLOT_LIMIT;
        Ok(army)
    }
}

/// 역직렬화 중간 형태. 상한·중복 검사를 통과해야 `Army` 가 된다.
#[derive(Deserialize)]
struct ArmyData {
    units: Vec<Unit>,
}
