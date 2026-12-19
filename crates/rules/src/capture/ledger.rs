//! 포획 개체와 중복 지급 방지 장부.

use std::collections::HashSet;

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::monster::Variant;

/// 포획에 성공한 개체. 전투 참가자의 `EntityId` 가 그대로 고유 ID 다.
/// 편입(부대 슬롯·방생·교체)은 server#9 가 이 값을 `Unit` 으로 바꿔 처리한다.
#[derive(Debug, Clone, PartialEq)]
pub struct TamedMonster {
    pub id: EntityId,
    pub species: Option<MonsterSpeciesId>,
    pub stats: Attributes,
    /// 포획 시점의 HP.
    pub hp: u32,
    /// 포획이 일어난 전투 틱.
    pub tick: u32,
    /// 개체 변이 (D-045). 포획 몬스터 유닛이 그대로 이어받는다. 없으면 일반 개체.
    pub variant: Option<Variant>,
    /// 테이밍을 시도해 성공한 플레이어 캐릭터. 공동 전투(D-189)에서 포획은 시도한 사람의 소유다. 옛 입력은 `None`.
    pub tamer: Option<EntityId>,
}

/// 이미 지급한 개체 ID 장부. 엔진이 영속화해 두고, 같은 개체를 두 번 지급하지 않는다.
#[derive(Debug, Clone, Default)]
pub struct TameLedger {
    issued: HashSet<EntityId>,
}

impl TameLedger {
    /// 지급한 개체 ID (영속용, 작은 것부터).
    pub fn issued(&self) -> Vec<EntityId> {
        let mut ids: Vec<EntityId> = self.issued.iter().copied().collect();
        ids.sort_by_key(|id| id.0);
        ids
    }

    /// 저장한 개체 ID 로 장부를 되살린다.
    pub fn from_issued(ids: impl IntoIterator<Item = EntityId>) -> TameLedger {
        TameLedger {
            issued: ids.into_iter().collect(),
        }
    }

    /// 처음 지급이면 `true`. 같은 개체를 다시 청구하면 `false`.
    pub fn claim(&mut self, monster: &TamedMonster) -> bool {
        self.issued.insert(monster.id)
    }
}
