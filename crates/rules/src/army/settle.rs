//! 전투 종료 시 포획 결과 정산.

use living_world_domain::EntityId;
use living_world_domain::monster::{MonsterSpecies, VariantTraitDef};
use living_world_domain::unit::{Army, PendingTamed};

use super::convert::unit_from_tamed;
use super::enlist::enlist;
use super::errors::ArmyCommandError;
use crate::capture::{TameLedger, TamedMonster};

/// 정산 결과: 새 상태와 개체별 처리.
#[derive(Debug, Clone, PartialEq)]
pub struct Settlement {
    pub army: Army,
    pub pending: PendingTamed,
    /// 부대에 바로 편입된 개체.
    pub enlisted: Vec<EntityId>,
    /// 슬롯이 없어 보류된 개체 (방생·교체 선택 대기).
    pub held: Vec<EntityId>,
    /// 보류 상한을 넘어 자동 방생된 개체 (방생된 순서). 같은 정산에서 보류됐다가 밀려난
    /// 개체도 포함하며, 그 개체는 `held` 에서 빠진다.
    pub auto_released: Vec<EntityId>,
}

/// 전투의 포획 결과(`BattleState::tamed()`)를 포획 순서대로 정산한다. 자리가 있으면 편입하고
/// 가득 차면 보류한다. 보류가 3마리를 넘으면 가장 오래된 개체를 자동 방생한다
/// (포획 틱이 이른 순, 같은 틱은 `tamed` 순서 = 전투 참가자 순서). 이미 지급한 개체(`ledger`)는 건너뛴다. `species` 는 종 정의 목록이다.
pub fn settle_tamed(
    army: &Army,
    pending: &PendingTamed,
    tamed: &[TamedMonster],
    species: &[MonsterSpecies],
    traits: &[VariantTraitDef],
    ledger: &mut TameLedger,
) -> Settlement {
    let mut result = Settlement {
        army: army.clone(),
        pending: pending.clone(),
        enlisted: Vec::new(),
        held: Vec::new(),
        auto_released: Vec::new(),
    };
    let mut ordered: Vec<&TamedMonster> = tamed.iter().collect();
    ordered.sort_by_key(|monster| monster.tick);
    for monster in ordered {
        if !ledger.claim(monster) {
            continue;
        }
        let def = monster
            .species
            .as_ref()
            .and_then(|id| species.iter().find(|s| &s.id == id));
        let unit = unit_from_tamed(monster, def, traits);
        let id = unit.id;
        match enlist(&result.army, unit) {
            Ok(next) => {
                result.army = next;
                result.enlisted.push(id);
            }
            Err(ArmyCommandError::Full { unit, .. }) => {
                if let Ok(evicted) = result.pending.hold(*unit) {
                    result.held.push(id);
                    if let Some(old) = evicted {
                        result.held.retain(|held| *held != old.id);
                        result.auto_released.push(old.id);
                    }
                }
            }
            Err(_) => {}
        }
    }
    result
}
