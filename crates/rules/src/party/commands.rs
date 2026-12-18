//! 파티 명령 규칙: 만들기·초대·수락·거절·나가기·내보내기·위임·해산. 거절되면 `book` 은 그대로다.
//! 시각(`now_ms`)은 호출한 쪽이 준다 (실시간 밀리초). 사람 이름 → 캐릭터 찾기는 엔진의 일이다.

use living_world_domain::EntityId;
use living_world_domain::party::{Invite, InviteId, Member, Party, PartyBook, PartyId, Presence};

use super::constants::{CAPACITY, INVITE_TTL_MS};
use super::errors::PartyError;
use super::events::{DisbandReason, LeaderReason, LeaveReason, PartyChange};
use super::membership::{dissolve, position, remove_member};

/// 파티를 만든다: 만든 사람이 파티장이고 혼자다 (초대로 사람이 모여야 파티가 된다).
///
/// # Errors
/// 이미 파티에 속해 있으면 `AlreadyInParty`.
pub fn create(book: &mut PartyBook, leader: EntityId) -> Result<Vec<PartyChange>, PartyError> {
    if book.party_of(leader).is_some() {
        return Err(PartyError::AlreadyInParty);
    }
    book.last_party += 1;
    let id = PartyId(book.last_party);
    book.parties.push(Party {
        id,
        leader,
        members: vec![Member {
            character: leader,
            presence: Presence::Online,
        }],
    });
    Ok(vec![PartyChange::Created { party: id, leader }])
}

/// 파티장이 `to` 를 초대한다. 멤버 수와 유효한 초대 수의 합이 정원을 넘을 수 없다.
///
/// # Errors
/// 파티가 없거나 파티장이 아니면 `NotInParty`·`NotPartyLeader`, 자기 자신이면 `SelfTarget`,
/// 상대가 이미 파티에 있으면 `AlreadyInParty`, 이미 초대했으면 `AlreadyInvited`, 정원이 차면 `PartyFull`.
pub fn invite(
    book: &mut PartyBook,
    from: EntityId,
    to: EntityId,
    now_ms: u64,
) -> Result<Vec<PartyChange>, PartyError> {
    let party = led_party(book, from)?;
    if from == to {
        return Err(PartyError::SelfTarget);
    }
    if book.party_of(to).is_some() {
        return Err(PartyError::AlreadyInParty);
    }
    let pending = book.live_invites(now_ms).filter(|i| i.party == party.id);
    if pending.clone().any(|i| i.to == to) {
        return Err(PartyError::AlreadyInvited);
    }
    if party.members.len() + pending.count() >= CAPACITY {
        return Err(PartyError::PartyFull);
    }
    let party = party.id;
    book.last_invite += 1;
    let expires_at_ms = now_ms.saturating_add(INVITE_TTL_MS);
    let id = InviteId(book.last_invite);
    book.invites.push(Invite {
        id,
        party,
        from,
        to,
        expires_at_ms,
    });
    Ok(vec![PartyChange::InviteSent {
        invite: id,
        party,
        to,
        expires_at_ms,
    }])
}

/// 받은 초대를 수락해 파티에 들어간다. 그 사람의 다른 초대는 거둔다.
///
/// # Errors
/// 내 초대가 아니면 `InviteNotFound`, 만료됐으면 `InviteExpired`, 이미 파티에 있으면 `AlreadyInParty`,
/// 그새 정원이 찼으면 `PartyFull`.
pub fn accept(
    book: &mut PartyBook,
    who: EntityId,
    invite: InviteId,
    now_ms: u64,
) -> Result<Vec<PartyChange>, PartyError> {
    let found = *own_invite(book, who, invite)?;
    if found.expires_at_ms <= now_ms {
        return Err(PartyError::InviteExpired);
    }
    if book.party_of(who).is_some() {
        return Err(PartyError::AlreadyInParty);
    }
    let at = position(book, found.party).ok_or(PartyError::InviteNotFound)?;
    if book.parties[at].members.len() >= CAPACITY {
        return Err(PartyError::PartyFull);
    }
    book.parties[at].members.push(Member {
        character: who,
        presence: Presence::Online,
    });
    let mut out = vec![PartyChange::Joined {
        party: found.party,
        member: who,
    }];
    book.invites.retain(|i| {
        let keep = i.to != who;
        if !keep && i.id != invite {
            out.push(PartyChange::InviteCancelled {
                invite: i.id,
                to: i.to,
            });
        }
        keep
    });
    Ok(out)
}

/// 받은 초대를 거절한다.
///
/// # Errors
/// 내 초대가 아니면 `InviteNotFound`, 이미 만료됐으면 `InviteExpired` (초대는 다음 `tick` 이 치운다).
pub fn decline(
    book: &mut PartyBook,
    who: EntityId,
    invite: InviteId,
    now_ms: u64,
) -> Result<Vec<PartyChange>, PartyError> {
    if own_invite(book, who, invite)?.expires_at_ms <= now_ms {
        return Err(PartyError::InviteExpired);
    }
    book.invites.retain(|i| i.id != invite);
    Ok(vec![PartyChange::InviteDeclined { invite, by: who }])
}

/// 스스로 파티를 나간다. 파티장이면 다음 멤버가 잇고, 한 명만 남으면 파티가 없어진다.
///
/// # Errors
/// 파티에 없으면 `NotInParty`.
pub fn leave(book: &mut PartyBook, who: EntityId) -> Result<Vec<PartyChange>, PartyError> {
    let party = book.party_of(who).ok_or(PartyError::NotInParty)?.id;
    let mut out = Vec::new();
    remove_member(book, party, who, LeaveReason::Left, &mut out);
    Ok(out)
}

/// 파티장이 멤버를 내보낸다.
///
/// # Errors
/// 파티장이 아니면 `NotInParty`·`NotPartyLeader`, 자기 자신이면 `SelfTarget`, 멤버가 아니면 `NotAMember`.
pub fn kick(
    book: &mut PartyBook,
    leader: EntityId,
    target: EntityId,
) -> Result<Vec<PartyChange>, PartyError> {
    let party = led_party(book, leader)?;
    if leader == target {
        return Err(PartyError::SelfTarget);
    }
    if !party.is_member(target) {
        return Err(PartyError::NotAMember);
    }
    let party = party.id;
    let mut out = Vec::new();
    remove_member(book, party, target, LeaveReason::Kicked, &mut out);
    Ok(out)
}

/// 파티장이 다른 멤버에게 파티장을 넘긴다.
///
/// # Errors
/// 파티장이 아니면 `NotInParty`·`NotPartyLeader`, 자기 자신이면 `SelfTarget`, 멤버가 아니면 `NotAMember`.
pub fn transfer(
    book: &mut PartyBook,
    leader: EntityId,
    target: EntityId,
) -> Result<Vec<PartyChange>, PartyError> {
    let party = led_party(book, leader)?;
    if leader == target {
        return Err(PartyError::SelfTarget);
    }
    if !party.is_member(target) {
        return Err(PartyError::NotAMember);
    }
    let id = party.id;
    let at = position(book, id).ok_or(PartyError::NotInParty)?;
    book.parties[at].leader = target;
    Ok(vec![PartyChange::LeaderChanged {
        party: id,
        from: leader,
        to: target,
        reason: LeaderReason::Transferred,
    }])
}

/// 파티장이 파티를 해산한다 (남은 초대도 거둔다).
///
/// # Errors
/// 파티장이 아니면 `NotInParty`·`NotPartyLeader`.
pub fn disband(book: &mut PartyBook, leader: EntityId) -> Result<Vec<PartyChange>, PartyError> {
    let party = led_party(book, leader)?.id;
    let mut out = Vec::new();
    dissolve(book, party, DisbandReason::ByLeader, &mut out);
    Ok(out)
}

/// 파티장이 이끄는 파티.
pub(super) fn led_party(book: &PartyBook, leader: EntityId) -> Result<&Party, PartyError> {
    let party = book.party_of(leader).ok_or(PartyError::NotInParty)?;
    if party.is_leader(leader) {
        Ok(party)
    } else {
        Err(PartyError::NotPartyLeader)
    }
}

/// 내게 온 초대 (없거나 남의 것이면 같은 `InviteNotFound`: 남의 초대 번호를 알아내지 못하게).
fn own_invite(book: &PartyBook, who: EntityId, invite: InviteId) -> Result<&Invite, PartyError> {
    book.invite(invite)
        .filter(|found| found.to == who)
        .ok_or(PartyError::InviteNotFound)
}
