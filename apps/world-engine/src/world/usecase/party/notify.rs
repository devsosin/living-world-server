//! 파티 변화 알림: 규칙이 돌려준 변화를 파티원 각자의 이벤트로 바꾼다. 이벤트 기록은 캐릭터마다라
//! 다른 파티원에게는 그 캐릭터를 잠깐 활성으로 올려 남긴다 (`WorldState::with_character`).

use std::collections::BTreeSet;

use living_world_domain::EntityId;
use living_world_domain::party::PartyBook;
use living_world_protocol::{EventBody, InviteEnd, MoveEnd, PartyInviteView};
use living_world_rules::party::{LeaveReason, PartyChange};

use super::travel::{announce as announce_members, party_members, proposal_view};
use super::view::view_of;
use crate::world::types::WorldState;
use crate::world::usecase::emit::emit;

/// 변화를 알린다. 파티 모습이 달라진 캐릭터마다 `party_updated` 한 번 (전체 모습), 초대 변화는 받는 사람에게.
/// `before` 는 규칙을 부르기 전의 장부다 (해산·탈퇴로 파티를 잃은 사람을 찾는 데 쓴다).
pub(super) fn announce(state: &mut WorldState, before: &PartyBook, changes: &[PartyChange]) {
    if changes.is_empty() {
        return;
    }
    let text = sentences(state, changes);
    for id in affected(before, &state.parties) {
        let party = state
            .parties
            .party_of(EntityId(id))
            .map(|party| view_of(state, party, id));
        let text = text.clone();
        state.with_character(id, |state| {
            emit(state, text, EventBody::PartyUpdated { party });
        });
    }
    for change in changes {
        invite_notice(state, change);
    }
    moves(state, changes);
}

/// 공동 이동 준비 확인의 변화를 파티원 모두에게 알린다 (제안·답·취소). 출발은 `travel::depart` 가 알린다.
pub(super) fn moves(state: &mut WorldState, changes: &[PartyChange]) {
    for change in changes {
        match *change {
            PartyChange::MoveProposed { party, proposal } => {
                let Some(found) = state
                    .parties
                    .moves
                    .iter()
                    .find(|p| p.id == proposal)
                    .cloned()
                else {
                    continue;
                };
                let who = state
                    .character_name(found.proposed_by.0)
                    .unwrap_or("누군가");
                let text =
                    format!("{who} 님이 파티 이동을 제안했다. 30초 안에 준비를 마쳐야 한다.");
                let body = EventBody::PartyMoveProposed {
                    travel: proposal_view(state, &found),
                };
                announce_members(state, &party_members(state, party), &text, &body);
            }
            PartyChange::MoveAnswered {
                party,
                proposal,
                member,
                ready,
            } => {
                let who = state.character_name(member.0).unwrap_or("누군가");
                let text = format!(
                    "{who} 님이 이동 준비를 {}.",
                    if ready { "마쳤다" } else { "취소했다" }
                );
                let body = EventBody::PartyMoveReady {
                    move_id: format!("pm_{}", proposal.0),
                    member,
                    ready,
                };
                announce_members(state, &party_members(state, party), &text, &body);
            }
            PartyChange::MoveCancelled { party, proposal } => {
                let body = EventBody::PartyMoveEnded {
                    move_id: format!("pm_{}", proposal.0),
                    reason: MoveEnd::Cancelled,
                };
                announce_members(
                    state,
                    &party_members(state, party),
                    "파티 이동이 취소되었다.",
                    &body,
                );
            }
            _ => {}
        }
    }
}

/// 파티 모습이 달라진 캐릭터 (번호 순): 전후 장부에서 소속 파티가 다르게 보이는 사람.
fn affected(before: &PartyBook, after: &PartyBook) -> BTreeSet<u64> {
    let members = |book: &PartyBook| -> BTreeSet<u64> {
        book.parties
            .iter()
            .flat_map(|party| party.members.iter().map(|member| member.character.0))
            .collect()
    };
    members(before)
        .union(&members(after))
        .copied()
        .filter(|&id| before.party_of(EntityId(id)) != after.party_of(EntityId(id)))
        .collect()
}

fn invite_notice(state: &mut WorldState, change: &PartyChange) {
    match *change {
        PartyChange::InviteSent {
            invite,
            to,
            expires_at_ms,
            ..
        } => {
            let Some(mine) = state.parties.invite(invite).copied() else {
                return;
            };
            let from_name = state
                .character_name(mine.from.0)
                .unwrap_or_default()
                .to_owned();
            let view = PartyInviteView {
                invite_id: invite.0,
                from: mine.from,
                from_name: from_name.clone(),
                expires_at_ms,
            };
            state.with_character(to.0, |state| {
                emit(
                    state,
                    format!("{from_name} 님이 파티에 초대했다."),
                    EventBody::PartyInviteReceived { invite: view },
                );
            });
        }
        PartyChange::InviteExpired { invite, to } => {
            ended(
                state,
                invite.0,
                to,
                InviteEnd::Expired,
                "파티 초대가 만료됐다.",
            );
        }
        PartyChange::InviteDeclined { invite, by } => {
            ended(
                state,
                invite.0,
                by,
                InviteEnd::Declined,
                "파티 초대를 거절했다.",
            );
        }
        PartyChange::InviteCancelled { invite, to } => {
            ended(
                state,
                invite.0,
                to,
                InviteEnd::Cancelled,
                "파티 초대가 취소됐다.",
            );
        }
        _ => {}
    }
}

fn ended(state: &mut WorldState, invite_id: u64, to: EntityId, reason: InviteEnd, text: &str) {
    state.with_character(to.0, |state| {
        emit(
            state,
            text.to_owned(),
            EventBody::PartyInviteEnded { invite_id, reason },
        );
    });
}

/// 변화들을 한 줄 서술로 (보는 사람과 무관한 문장을 이어 붙인다).
fn sentences(state: &WorldState, changes: &[PartyChange]) -> String {
    let name = |id: EntityId| state.character_name(id.0).unwrap_or("누군가").to_owned();
    changes
        .iter()
        .filter_map(|change| match *change {
            PartyChange::Created { .. } => Some("파티를 만들었다.".to_owned()),
            PartyChange::Joined { member, .. } => {
                Some(format!("{} 님이 파티에 들어왔다.", name(member)))
            }
            PartyChange::Left { member, reason, .. } => Some(match reason {
                LeaveReason::Left => format!("{} 님이 파티를 떠났다.", name(member)),
                LeaveReason::Kicked => format!("{} 님이 파티에서 내보내졌다.", name(member)),
                LeaveReason::AutoLeft => {
                    format!("{} 님이 오래 끊겨 파티에서 빠졌다.", name(member))
                }
            }),
            PartyChange::LeaderChanged { to, .. } => {
                Some(format!("{} 님이 새 파티장이 되었다.", name(to)))
            }
            PartyChange::PresenceChanged { member, online, .. } => Some(format!(
                "{} 님이 {}.",
                name(member),
                if online {
                    "접속했다"
                } else {
                    "오프라인이 되었다"
                }
            )),
            PartyChange::Disbanded { .. } => Some("파티가 해산되었다.".to_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join(" ")
}
