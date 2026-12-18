//! 공동 이동 준비 확인 규칙 (D-187): 파티장이 목적지를 제안하면 실시간 30초 동안 멤버가 준비 여부를 답한다.
//! 전원(접속 중인 답할 수 있는 멤버)이 준비하면 바로, 아니면 시간이 되면 준비한 멤버만 출발한다 (`Departure`).
//! 경로·속도·조우는 엔진이 `rules::movement` 로 한다: 여기는 누가 가는지만 정한다. 거절되면 `book` 은 그대로다.

use living_world_domain::EntityId;
use living_world_domain::map::MapPoint;
use living_world_domain::party::{MoveId, MoveProposal, Party, PartyBook, Presence};

use super::commands::led_party;
use super::constants::{MIN_GROUP, READY_CHECK_MS};
use super::errors::PartyError;
use super::events::PartyChange;

/// 제안 내용 (엔진이 멤버 상태와 지도에서 만들어 준다).
#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub target: MapPoint,
    pub run: bool,
    /// 답할 수 있는 멤버 (파티장 포함, 가입 순서).
    pub eligible: Vec<EntityId>,
    pub speed_kmh: f64,
    pub slowest: EntityId,
}

/// 끝난 준비 확인이 정한 출발 명단.
#[derive(Debug, Clone, PartialEq)]
pub struct Departure {
    pub proposal: MoveProposal,
    /// 출발하는 멤버 (준비했고 지금 접속 중인 사람, 가입 순서).
    pub travellers: Vec<EntityId>,
    /// 파티에 남은 채 제자리에 머무는 멤버 (가입 순서).
    pub stayed: Vec<EntityId>,
}

/// 규칙 하나가 만든 결과: 알릴 변화와, 준비 확인이 끝났으면 출발 명단.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MoveOutcome {
    pub changes: Vec<PartyChange>,
    pub departure: Option<Departure>,
}

/// 파티장이 공동 이동을 제안할 수 있는 파티 (길찾기 같은 비싼 일을 하기 전에 먼저 거르는 데 쓴다).
///
/// # Errors
/// 파티가 없거나 파티장이 아니면 `NotInParty`·`NotPartyLeader`, 이미 확인 중이면 `MoveInProgress`.
pub fn open_party(book: &PartyBook, leader: EntityId) -> Result<&Party, PartyError> {
    let party = led_party(book, leader)?;
    if book.move_of(party.id).is_some() {
        return Err(PartyError::MoveInProgress);
    }
    Ok(party)
}

/// 파티장이 공동 이동을 제안한다. 제안자는 제안과 함께 준비한다.
///
/// # Errors
/// `open_party` 의 거절, 함께 갈 사람(파티장 포함)이 둘보다 적으면 `NoOneToGo`.
pub fn propose(
    book: &mut PartyBook,
    leader: EntityId,
    draft: Draft,
    now_ms: u64,
) -> Result<MoveOutcome, PartyError> {
    let party = open_party(book, leader)?.id;
    if draft.eligible.len() < MIN_GROUP || !draft.eligible.contains(&leader) {
        return Err(PartyError::NoOneToGo);
    }
    book.last_move += 1;
    let id = MoveId(book.last_move);
    book.moves.push(MoveProposal {
        id,
        party,
        proposed_by: leader,
        target: draft.target,
        run: draft.run,
        eligible: draft.eligible,
        ready: vec![leader],
        deadline_ms: now_ms.saturating_add(READY_CHECK_MS),
        speed_kmh: draft.speed_kmh,
        slowest: draft.slowest,
    });
    Ok(MoveOutcome {
        changes: vec![PartyChange::MoveProposed {
            party,
            proposal: id,
        }],
        departure: None,
    })
}

/// 멤버가 준비 여부를 답한다 (마감 전에는 몇 번이든 바꿀 수 있다). 답할 수 있는 멤버가 모두 준비하면 곧 출발한다.
///
/// # Errors
/// 파티가 없으면 `NotInParty`, 그 확인이 없거나 마감됐으면 `MoveNotFound` (마감은 다음 `settle` 이 처리한다),
/// 답할 수 없는 멤버면 `NotEligible`.
pub fn answer(
    book: &mut PartyBook,
    who: EntityId,
    proposal: MoveId,
    ready: bool,
    now_ms: u64,
) -> Result<MoveOutcome, PartyError> {
    let party = book.party_of(who).ok_or(PartyError::NotInParty)?.id;
    let found = book
        .moves
        .iter_mut()
        .find(|p| p.party == party && p.id == proposal && p.deadline_ms > now_ms)
        .ok_or(PartyError::MoveNotFound)?;
    if !found.eligible.contains(&who) {
        return Err(PartyError::NotEligible);
    }
    let was_ready = found.ready.contains(&who);
    if ready && !was_ready {
        found.ready.push(who);
    } else if !ready {
        found.ready.retain(|&id| id != who);
    }
    let mut outcome = MoveOutcome {
        changes: vec![PartyChange::MoveAnswered {
            party,
            proposal,
            member: who,
            ready,
        }],
        departure: None,
    };
    if everyone_ready(book, proposal) {
        outcome.departure = close(book, proposal);
    }
    Ok(outcome)
}

/// 마감이 된 준비 확인을 모두 닫는다: 준비한 멤버가 출발하고, 갈 사람이 없으면 취소한다.
pub fn settle(book: &mut PartyBook, now_ms: u64) -> Vec<MoveOutcome> {
    let due: Vec<MoveId> = book
        .moves
        .iter()
        .filter(|p| p.deadline_ms <= now_ms)
        .map(|p| p.id)
        .collect();
    due.into_iter()
        .map(|id| {
            let party = book.moves.iter().find(|p| p.id == id).map(|p| p.party);
            match close(book, id) {
                Some(departure) => MoveOutcome {
                    changes: Vec::new(),
                    departure: Some(departure),
                },
                None => MoveOutcome {
                    changes: party
                        .map(|party| PartyChange::MoveCancelled {
                            party,
                            proposal: id,
                        })
                        .into_iter()
                        .collect(),
                    departure: None,
                },
            }
        })
        .collect()
}

/// 마감 시각이 지난 준비 확인이 있는가 (가벼운 선검사).
pub fn due(book: &PartyBook, now_ms: u64) -> bool {
    book.moves.iter().any(|p| p.deadline_ms <= now_ms)
}

/// 접속 중인 답할 수 있는 멤버가 모두 준비했는가.
fn everyone_ready(book: &PartyBook, proposal: MoveId) -> bool {
    let Some(found) = book.moves.iter().find(|p| p.id == proposal) else {
        return false;
    };
    let Some(party) = book.party(found.party) else {
        return false;
    };
    found
        .eligible
        .iter()
        .filter(|&&id| {
            party
                .member(id)
                .is_some_and(|m| m.presence == Presence::Online)
        })
        .all(|id| found.ready.contains(id))
}

/// 확인을 거두고 출발 명단을 만든다. 출발할 사람이 없으면 `None` (확인은 거둔다).
fn close(book: &mut PartyBook, proposal: MoveId) -> Option<Departure> {
    let at = book.moves.iter().position(|p| p.id == proposal)?;
    let found = book.moves.remove(at);
    let party = book.party(found.party)?;
    let travellers: Vec<EntityId> = party
        .online()
        .map(|m| m.character)
        .filter(|id| found.ready.contains(id))
        .collect();
    if travellers.is_empty() {
        return None;
    }
    let stayed = party
        .members
        .iter()
        .map(|m| m.character)
        .filter(|id| !travellers.contains(id))
        .collect();
    Some(Departure {
        proposal: found,
        travellers,
        stayed,
    })
}
