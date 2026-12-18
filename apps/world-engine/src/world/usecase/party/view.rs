//! 파티 스냅샷 모습: 내 파티와 받은 초대. 파티원끼리만 정확한 값을 본다 (비파티원에게는 파티가 보이지 않는다).

use living_world_domain::EntityId;
use living_world_domain::party::{Party, Presence};
use living_world_protocol::{PartyInviteView, PartyMemberView, PartyView};

use super::travel::view as travel_view;
use crate::world::types::WorldState;

/// `character` 가 속한 파티.
pub(in crate::world) fn party_view(state: &WorldState, character: u64) -> Option<PartyView> {
    let party = state.parties.party_of(EntityId(character))?;
    Some(view_of(state, party, character))
}

/// 파티 하나의 모습 (이름은 명부에서). `viewer` 는 보는 멤버: 함께 가는 이동은 그 멤버가 짝일 때만 보인다.
pub(super) fn view_of(state: &WorldState, party: &Party, viewer: u64) -> PartyView {
    PartyView {
        id: party.id.0,
        leader: party.leader,
        members: party
            .members
            .iter()
            .map(|member| PartyMemberView {
                character_ref: member.character,
                name: state
                    .character_name(member.character.0)
                    .unwrap_or_default()
                    .to_owned(),
                online: member.presence == Presence::Online,
            })
            .collect(),
        travel: travel_view(state, party, viewer),
    }
}

/// `character` 가 받은 유효한 초대 (보낸 순).
pub(in crate::world) fn invites(
    state: &WorldState,
    character: u64,
    now_ms: u64,
) -> Vec<PartyInviteView> {
    state
        .parties
        .live_invites(now_ms)
        .filter(|invite| invite.to.0 == character)
        .map(|invite| PartyInviteView {
            invite_id: invite.id.0,
            from: invite.from,
            from_name: state
                .character_name(invite.from.0)
                .unwrap_or_default()
                .to_owned(),
            expires_at_ms: invite.expires_at_ms,
        })
        .collect()
}
