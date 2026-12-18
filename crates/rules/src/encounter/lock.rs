//! 조우 잠금 규칙 (SRV-75, D-190): 전투 인스턴스가 만들어지는 순간 개체를 잠그고 전투가 끝나면 푼다.
//! 월드 액터가 단일 writer 라 두 요청이 겹치면 먼저 도착한 것만 잠근다. 순수 함수라 I/O 가 없다.

use living_world_domain::EntityId;
use living_world_domain::roamer::{EncounterLock, EncounterLocks, RoamerId};
use thiserror::Error;

/// 잠금 거절 사유 (`ENCOUNTER_LOCKED`). 거절되면 장부는 그대로다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LockError {
    /// 이미 다른 전투가 쥐고 있다.
    #[error("이미 조우 중인 개체다")]
    Locked,
}

/// `battle` 이 `roamer` 를 잠근다. 이미 잠겨 있으면 거절한다 (같은 전투가 되풀이해도 거절: 잠금은 한 번이다).
pub fn acquire(
    locks: &mut EncounterLocks,
    roamer: RoamerId,
    battle: u64,
    participants: &[EntityId],
) -> Result<(), LockError> {
    let lock = EncounterLock {
        battle,
        participants: participants.to_vec(),
    };
    if locks.insert(roamer, lock) {
        Ok(())
    } else {
        Err(LockError::Locked)
    }
}

/// `character` 가 `roamer` 에 다가가거나 싸울 수 있는가: 잠겨 있지 않거나 그 전투의 참가자다.
pub fn check_access(
    locks: &EncounterLocks,
    roamer: RoamerId,
    character: EntityId,
) -> Result<(), LockError> {
    if locks.is_engaged_for(roamer, character) {
        Err(LockError::Locked)
    } else {
        Ok(())
    }
}

/// 전투가 끝났다: 그 전투가 쥔 잠금을 모두 푼다 (잠금이 없어도 안전하다). 풀린 개체를 돌려준다.
pub fn release_battle(locks: &mut EncounterLocks, battle: u64) -> Vec<RoamerId> {
    locks.remove_battle(battle)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WOLVES: RoamerId = RoamerId(7);
    const A: EntityId = EntityId(1);
    const B: EntityId = EntityId(2);
    const C: EntityId = EntityId(3);

    #[test]
    fn the_first_acquire_wins_and_the_second_is_refused_untouched() {
        let mut locks = EncounterLocks::default();
        acquire(&mut locks, WOLVES, 1, &[A, B]).unwrap();
        assert_eq!(acquire(&mut locks, WOLVES, 2, &[C]), Err(LockError::Locked));
        let held = locks.get(WOLVES).unwrap();
        assert_eq!(
            (held.battle, held.participants.as_slice()),
            (1, &[A, B][..])
        );
    }

    #[test]
    fn only_participants_may_reach_a_locked_roamer() {
        let mut locks = EncounterLocks::default();
        assert_eq!(check_access(&locks, WOLVES, C), Ok(()));
        acquire(&mut locks, WOLVES, 1, &[A, B]).unwrap();
        assert_eq!(check_access(&locks, WOLVES, A), Ok(()));
        assert_eq!(check_access(&locks, WOLVES, C), Err(LockError::Locked));
        assert!(locks.is_engaged_for(WOLVES, C) && !locks.is_engaged_for(WOLVES, B));
    }

    #[test]
    fn releasing_a_battle_frees_only_its_roamers_and_is_idempotent() {
        let mut locks = EncounterLocks::default();
        acquire(&mut locks, WOLVES, 1, &[A]).unwrap();
        acquire(&mut locks, RoamerId(8), 2, &[B]).unwrap();
        assert_eq!(release_battle(&mut locks, 1), vec![WOLVES]);
        assert!(release_battle(&mut locks, 1).is_empty());
        assert!(!locks.is_locked(WOLVES) && locks.is_locked(RoamerId(8)));
        assert_eq!(acquire(&mut locks, WOLVES, 3, &[C]), Ok(()));
    }
}
