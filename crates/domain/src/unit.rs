//! 부대 구성원(유닛)과 부대(슬롯 상한 8).

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::EntityId;
use crate::constants::ARMY_SLOT_LIMIT;
use crate::ids::MonsterSpeciesId;
use crate::stats::Stats;

/// 유닛의 출처.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UnitKind {
    Mercenary,
    Soldier,
    /// 포획 몬스터. 종을 기억한다.
    CapturedMonster {
        species: MonsterSpeciesId,
    },
}

/// 유닛 상태. 패배 시 부대 유닛은 부상이 된다 (DOC-4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitStatus {
    Ready,
    Injured,
}

/// 고유 ID 를 가진 부대 구성원.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Unit {
    pub id: EntityId,
    pub name: String,
    pub kind: UnitKind,
    pub stats: Stats,
    pub hp: u32,
    pub status: UnitStatus,
}

/// 부대 편입·검증 실패.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum ArmyError {
    /// 슬롯이 가득 찼다. 유닛(포획 개체)을 돌려줘 ID 를 잃지 않게 한다 (DOC-2).
    #[error("부대 슬롯이 가득 찼다 (상한 {ARMY_SLOT_LIMIT})")]
    Full(Box<Unit>),
    #[error("유닛 ID 중복: {0:?}")]
    DuplicateUnit(EntityId),
}

/// 부대. 용병·사병·포획 몬스터 모두 1칸을 쓰며, 시작은 0명이다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "ArmyData")]
pub struct Army {
    units: Vec<Unit>,
}

impl Army {
    /// 빈 부대 (솔로 시작).
    pub fn empty() -> Army {
        Army { units: Vec::new() }
    }

    /// 편성된 유닛.
    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    /// 쓰는 슬롯 수.
    pub fn used_slots(&self) -> usize {
        self.units.len()
    }

    /// 슬롯 상한.
    pub fn capacity(&self) -> usize {
        ARMY_SLOT_LIMIT
    }

    /// 유닛을 편입한다.
    ///
    /// # Errors
    /// 슬롯이 가득 차면 `ArmyError::Full`(유닛을 돌려줌), ID 가 겹치면 `DuplicateUnit`.
    pub fn try_add(&mut self, unit: Unit) -> Result<(), ArmyError> {
        if self.units.iter().any(|existing| existing.id == unit.id) {
            return Err(ArmyError::DuplicateUnit(unit.id));
        }
        if self.units.len() >= ARMY_SLOT_LIMIT {
            return Err(ArmyError::Full(Box::new(unit)));
        }
        self.units.push(unit);
        Ok(())
    }
}

/// 역직렬화 중간 형태. 상한·중복 검사를 통과해야 `Army` 가 된다.
#[derive(Deserialize)]
struct ArmyData {
    units: Vec<Unit>,
}

impl TryFrom<ArmyData> for Army {
    type Error = ArmyError;

    fn try_from(data: ArmyData) -> Result<Army, ArmyError> {
        let mut army = Army::empty();
        for unit in data.units {
            army.try_add(unit)?;
        }
        Ok(army)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(id: u64) -> Unit {
        Unit {
            id: EntityId(id),
            name: format!("unit-{id}"),
            kind: UnitKind::CapturedMonster {
                species: MonsterSpeciesId::new("wolf"),
            },
            stats: Stats {
                max_hp: 10,
                max_mp: 0,
                attack: 1,
                defense: 1,
                accuracy: 1,
                evasion: 1,
            },
            hp: 10,
            status: UnitStatus::Ready,
        }
    }

    #[test]
    fn empty_army_is_zero_of_eight() {
        let army = Army::empty();
        assert_eq!((army.used_slots(), army.capacity()), (0, 8));
    }

    #[test]
    fn ninth_unit_is_rejected_and_returned_with_its_id() {
        let mut army = Army::empty();
        for id in 1..=8 {
            army.try_add(unit(id)).unwrap();
        }
        let error = army.try_add(unit(9)).unwrap_err();
        assert_eq!(error, ArmyError::Full(Box::new(unit(9))));
        assert_eq!(army.used_slots(), 8);
    }

    #[test]
    fn duplicate_unit_id_is_rejected() {
        let mut army = Army::empty();
        army.try_add(unit(1)).unwrap();
        assert_eq!(
            army.try_add(unit(1)),
            Err(ArmyError::DuplicateUnit(EntityId(1)))
        );
    }

    #[test]
    fn deserializing_an_overfull_army_fails() {
        let units: Vec<Unit> = (1..=9).map(unit).collect();
        let json = serde_json::json!({ "units": units }).to_string();
        assert!(serde_json::from_str::<Army>(&json).is_err());
    }

    #[test]
    fn army_roundtrips_through_json() {
        let mut army = Army::empty();
        army.try_add(unit(1)).unwrap();
        let json = serde_json::to_string(&army).unwrap();
        assert_eq!(serde_json::from_str::<Army>(&json).unwrap(), army);
    }
}
