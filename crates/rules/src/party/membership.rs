//! 파티 멤버 구성을 바꾸는 공통 길: 명령(나가기·내보내기)과 자동 탈퇴가 같은 코드로 지나간다.

use living_world_domain::EntityId;
use living_world_domain::party::{PartyBook, PartyId, Presence};

use super::constants::MIN_GROUP;
use super::events::{DisbandReason, LeaderReason, LeaveReason, PartyChange};

/// 파티의 위치 (없으면 이미 사라진 파티다).
pub(super) fn position(book: &PartyBook, party: PartyId) -> Option<usize> {
    book.parties.iter().position(|p| p.id == party)
}

/// 그 파티가 보낸 초대를 모두 거둔다.
pub(super) fn cancel_invites_of(book: &mut PartyBook, party: PartyId, out: &mut Vec<PartyChange>) {
    book.invites.retain(|invite| {
        let keep = invite.party != party;
        if !keep {
            out.push(PartyChange::InviteCancelled {
                invite: invite.id,
                to: invite.to,
            });
        }
        keep
    });
}

/// 파티를 없앤다 (초대와 준비 확인도 함께 거둔다).
pub(super) fn dissolve(
    book: &mut PartyBook,
    party: PartyId,
    reason: DisbandReason,
    out: &mut Vec<PartyChange>,
) {
    cancel_invites_of(book, party, out);
    drop_move(book, party, out);
    book.parties.retain(|p| p.id != party);
    out.push(PartyChange::Disbanded { party, reason });
}

/// 멤버를 뺀다. 파티장이 빠지면 다음 멤버가 잇고(접속 중인 첫 멤버, 없으면 가입 순서 첫 멤버),
/// 멤버가 한 명 이하로 줄면 파티를 없앤다 (혼자는 파티가 아니다).
pub(super) fn remove_member(
    book: &mut PartyBook,
    party: PartyId,
    member: EntityId,
    reason: LeaveReason,
    out: &mut Vec<PartyChange>,
) {
    let Some(at) = position(book, party) else {
        return;
    };
    let entry = &mut book.parties[at];
    let Some(index) = entry.members.iter().position(|m| m.character == member) else {
        return;
    };
    entry.members.remove(index);
    out.push(PartyChange::Left {
        party,
        member,
        reason,
    });
    forget_in_move(book, party, member, out);
    let entry = &mut book.parties[at];
    if entry.members.len() < MIN_GROUP {
        dissolve(book, party, DisbandReason::TooFew, out);
        return;
    }
    if entry.leader == member {
        let successor = entry
            .online()
            .next()
            .or_else(|| entry.members.first())
            .map(|m| m.character);
        if let Some(to) = successor {
            entry.leader = to;
            out.push(PartyChange::LeaderChanged {
                party,
                from: member,
                to,
                reason: LeaderReason::Succeeded,
            });
        }
    }
}

/// 멤버가 `since` 부터 끊겨 있다면 그 시각.
pub(super) fn offline_since(presence: Presence) -> Option<u64> {
    match presence {
        Presence::Online => None,
        Presence::Offline { since_ms } => Some(since_ms),
    }
}

/// 파티의 준비 확인을 거두고 알린다 (없으면 아무것도 안 한다).
pub(super) fn drop_move(book: &mut PartyBook, party: PartyId, out: &mut Vec<PartyChange>) {
    book.moves.retain(|proposal| {
        let keep = proposal.party != party;
        if !keep {
            out.push(PartyChange::MoveCancelled {
                party,
                proposal: proposal.id,
            });
        }
        keep
    });
}

/// 빠진 멤버를 준비 확인에서 지운다. 제안자가 빠졌거나 함께 갈 사람이 둘보다 적게 남으면 확인을 거둔다.
pub(super) fn forget_in_move(
    book: &mut PartyBook,
    party: PartyId,
    member: EntityId,
    out: &mut Vec<PartyChange>,
) {
    let Some(proposal) = book.moves.iter_mut().find(|p| p.party == party) else {
        return;
    };
    proposal.eligible.retain(|&id| id != member);
    proposal.ready.retain(|&id| id != member);
    if proposal.proposed_by == member || proposal.eligible.len() < MIN_GROUP {
        drop_move(book, party, out);
    }
}
