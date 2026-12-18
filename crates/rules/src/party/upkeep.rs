//! 시간이 만드는 파티 변화: 접속 표시, 초대 만료, 파티장 자동 위임, 오래 끊긴 멤버의 자동 탈퇴 (D-186).
//! 엔진이 접속·끊김마다 `set_online`·`set_offline` 을, 주기적으로 `tick` 을 부른다.

use living_world_domain::EntityId;
use living_world_domain::party::{PartyBook, PartyId, Presence};

use super::constants::{AUTO_LEAVE_MS, LEADER_GRACE_MS};
use super::events::{LeaderReason, LeaveReason, PartyChange};
use super::membership::{offline_since, position, remove_member};

/// 멤버가 접속했다. 파티에 없거나 이미 접속 중이면 변화 없음.
pub fn set_online(book: &mut PartyBook, who: EntityId) -> Vec<PartyChange> {
    set_presence(book, who, Presence::Online)
}

/// 멤버의 연결이 끊겼다 (`now_ms` 부터 센다). 이미 끊겨 있으면 처음 끊긴 시각을 그대로 둔다.
pub fn set_offline(book: &mut PartyBook, who: EntityId, now_ms: u64) -> Vec<PartyChange> {
    set_presence(book, who, Presence::Offline { since_ms: now_ms })
}

fn set_presence(book: &mut PartyBook, who: EntityId, next: Presence) -> Vec<PartyChange> {
    let Some(party) = book.parties.iter_mut().find(|p| p.is_member(who)) else {
        return Vec::new();
    };
    let party_id = party.id;
    let Some(member) = party.members.iter_mut().find(|m| m.character == who) else {
        return Vec::new();
    };
    let was_online = member.presence == Presence::Online;
    let now_online = next == Presence::Online;
    if was_online == now_online {
        return Vec::new();
    }
    member.presence = next;
    vec![PartyChange::PresenceChanged {
        party: party_id,
        member: who,
        online: now_online,
    }]
}

/// 시간이 흐른 만큼 파티를 정리한다: 만료된 초대를 치우고, 30분 넘게 끊긴 멤버를 탈퇴시키고,
/// 120초 넘게 끊긴 파티장의 자리를 접속 중인 다음 멤버(가입 순서)에게 넘긴다. 몇 번 불러도 같은 결과(멱등)다.
pub fn tick(book: &mut PartyBook, now_ms: u64) -> Vec<PartyChange> {
    let mut out = Vec::new();
    book.invites.retain(|invite| {
        let keep = invite.expires_at_ms > now_ms;
        if !keep {
            out.push(PartyChange::InviteExpired {
                invite: invite.id,
                to: invite.to,
            });
        }
        keep
    });
    let ids: Vec<PartyId> = book.parties.iter().map(|p| p.id).collect();
    for id in ids {
        auto_leave(book, id, now_ms, &mut out);
        auto_delegate(book, id, now_ms, &mut out);
    }
    out
}

/// 끊긴 지 `AUTO_LEAVE_MS` 이상인 멤버를 가입 순서대로 뺀다.
fn auto_leave(book: &mut PartyBook, party: PartyId, now_ms: u64, out: &mut Vec<PartyChange>) {
    let Some(at) = position(book, party) else {
        return;
    };
    let gone: Vec<EntityId> = book.parties[at]
        .members
        .iter()
        .filter(|m| {
            offline_since(m.presence)
                .is_some_and(|since| now_ms.saturating_sub(since) >= AUTO_LEAVE_MS)
        })
        .map(|m| m.character)
        .collect();
    for member in gone {
        remove_member(book, party, member, LeaveReason::AutoLeft, out);
    }
}

/// 파티장이 `LEADER_GRACE_MS` 이상 끊겨 있으면 접속 중인 첫 멤버(가입 순서)에게 넘긴다. 접속 중인 멤버가 없으면 그대로 둔다.
fn auto_delegate(book: &mut PartyBook, party: PartyId, now_ms: u64, out: &mut Vec<PartyChange>) {
    let Some(at) = position(book, party) else {
        return;
    };
    let entry = &mut book.parties[at];
    let leader_gone = entry
        .member(entry.leader)
        .and_then(|m| offline_since(m.presence))
        .is_some_and(|since| now_ms.saturating_sub(since) >= LEADER_GRACE_MS);
    if !leader_gone {
        return;
    }
    let Some(next) = entry.online().next().map(|m| m.character) else {
        return;
    };
    let from = entry.leader;
    entry.leader = next;
    out.push(PartyChange::LeaderChanged {
        party,
        from,
        to: next,
        reason: LeaderReason::AutoDelegated,
    });
}
