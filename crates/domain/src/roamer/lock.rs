//! 조우 잠금 장부 (SRV-75, D-190): 전투 인스턴스가 만들어지는 순간 상대 개체를 잠근다.
//! 잠긴 개체는 다른 플레이어에게 "조우 중" 으로 보이고 접근·전투는 거절된다. 비참가자는 끼어들 수 없다.
//! 데이터와 조회만 있고 잠그고 푸는 규칙은 `rules::encounter` 에 있다. 저장하지 않는다
//! (전투가 끊기면 재시작 뒤 같은 전투를 다시 돌려 끝내므로 잠금은 남지 않는다).

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use super::RoamerId;
use crate::EntityId;

/// 한 개체의 잠금: 어느 전투가 쥐고 있고 누가 그 안에 있는가.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncounterLock {
    /// 잠근 전투 번호 (전투가 끝나면 이 번호로 푼다).
    pub battle: u64,
    /// 전투 참가자. 이들만 잠긴 개체에 다가갈 수 있다.
    pub participants: Vec<EntityId>,
}

/// 월드의 모든 조우 잠금. 개체 하나에 잠금은 하나뿐이다.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EncounterLocks {
    held: BTreeMap<RoamerId, EncounterLock>,
}

impl EncounterLocks {
    pub fn get(&self, roamer: RoamerId) -> Option<&EncounterLock> {
        self.held.get(&roamer)
    }

    pub fn is_locked(&self, roamer: RoamerId) -> bool {
        self.held.contains_key(&roamer)
    }

    /// `character` 에게 `roamer` 가 "조우 중" 인가: 잠겨 있고 그 전투 참가자가 아니다.
    pub fn is_engaged_for(&self, roamer: RoamerId, character: EntityId) -> bool {
        self.get(roamer)
            .is_some_and(|lock| !lock.participants.contains(&character))
    }

    pub fn len(&self) -> usize {
        self.held.len()
    }

    pub fn is_empty(&self) -> bool {
        self.held.is_empty()
    }

    /// 규칙(`rules::encounter`)만 부른다: 잠금을 넣는다 (이미 있으면 덮어쓰지 않는다).
    pub fn insert(&mut self, roamer: RoamerId, lock: EncounterLock) -> bool {
        match self.held.entry(roamer) {
            Entry::Vacant(slot) => {
                slot.insert(lock);
                true
            }
            Entry::Occupied(_) => false,
        }
    }

    /// 그 전투가 쥔 잠금을 모두 풀고 풀린 개체를 돌려준다.
    pub fn remove_battle(&mut self, battle: u64) -> Vec<RoamerId> {
        let freed: Vec<RoamerId> = self
            .held
            .iter()
            .filter(|(_, lock)| lock.battle == battle)
            .map(|(id, _)| *id)
            .collect();
        for id in &freed {
            self.held.remove(id);
        }
        freed
    }
}
