//! 파티 명령과 시간 처리 (D-186, #515): 규칙은 `rules::party` 가 전부 하고(순수), 여기서는 요청을 규칙 호출로 옮기고
//! 일어난 변화를 파티원 각자의 이벤트로 알린다. 시각은 실시간(Unix ms)이라 게임 시계·예약 작업 큐를 쓰지 않는다.

mod notify;
mod travel;
mod view;

use std::sync::Arc;

use living_world_domain::EntityId;
use living_world_domain::party::{InviteId, PartyBook};
use living_world_protocol::{ActionAccepted, ActionId, ActionJobId, ActionRequest, ErrorCode};
use living_world_rules::party::{
    self, MoveOutcome, PartyChange, PartyError, set_offline, set_online,
};

use super::change::Rejection;
use super::view as world_view;
use crate::clock::Clock;
use crate::clock::ClockReading;
use crate::world::errors::WorldError;
use crate::world::repository::WorldStore;
use crate::world::roster::{Lease, Seat};
use crate::world::types::WorldState;

pub(super) use travel::{battle_members, departed_id};
pub(in crate::world) use view::{invites, party_view};

/// 파티 규칙을 몇 초마다 돌릴까 (초대 만료·자동 위임·자동 탈퇴·준비 확인 마감은 이 간격 안에서 반영된다).
pub const TICK_SECONDS: u64 = 1;

/// 이 모듈이 처리하는 행동인가.
pub(super) fn handles(action: ActionId) -> bool {
    matches!(
        action,
        ActionId::PartyCreate
            | ActionId::PartyInvite
            | ActionId::PartyAccept
            | ActionId::PartyDecline
            | ActionId::PartyLeave
            | ActionId::PartyKick
            | ActionId::PartyTransfer
            | ActionId::PartyDisband
            | ActionId::PartyProposeMove
            | ActionId::PartyReady
            | ActionId::PartySplit
    )
}

/// `available_actions` 후보: 지금 파티 상태에서 의미 있는 파티 행동. 만료는 보지 않는다(다음 틱이 치운다).
pub(super) fn available(state: &WorldState) -> Vec<ActionId> {
    let me = EntityId(state.roster.active());
    let Some(mine) = state.parties.party_of(me) else {
        let mut ids = vec![ActionId::PartyCreate];
        if state.parties.invites.iter().any(|invite| invite.to == me) {
            ids.extend([ActionId::PartyAccept, ActionId::PartyDecline]);
        }
        return ids;
    };
    let mut ids = vec![ActionId::PartyLeave];
    if mine.is_leader(me) {
        ids.extend([
            ActionId::PartyInvite,
            ActionId::PartyDisband,
            ActionId::PartyKick,
            ActionId::PartyTransfer,
        ]);
    }
    ids.extend(travel::available(state, mine, me));
    ids
}

/// 파티 행동 하나를 처리한다. 거절이면 파티 장부는 그대로다.
pub(super) fn apply(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<ActionAccepted, Rejection> {
    let me = EntityId(state.roster.active());
    let at = now.server_time_ms;
    let target = request.target_id.as_deref();
    let action = request.action_id;
    let before = state.parties.clone();
    let result = match action {
        ActionId::PartyProposeMove => travel::propose(state, now, request),
        ActionId::PartyReady => travel::ready(state, at, request),
        ActionId::PartySplit => travel::split(state, now, request).map(|()| MoveOutcome::default()),
        _ => membership(state, me, action, target, at).map(|changes| MoveOutcome {
            changes,
            departure: None,
        }),
    };
    let outcome = match result {
        Ok(outcome) => outcome,
        Err(rejection) => {
            // 초대 명령은 파티를 만들고 나서 실패할 수 있다: 거절이면 장부를 되돌린다.
            state.parties = before;
            return Err(rejection);
        }
    };
    notify::announce(state, &before, &outcome.changes);
    if let Some(departure) = outcome.departure {
        travel::depart(state, now, departure);
    }
    state.last_job += 1;
    Ok(ActionAccepted {
        action_job_id: ActionJobId(format!("job_{}", state.last_job)),
        game_start_seconds: None,
        game_end_seconds: None,
        real_duration_seconds: 0,
        state_version: state.state_version,
        available_actions: world_view::available_ids(state, now.game_time),
    })
}

/// 파티 구성 명령 (만들기·초대·수락·거절·나가기·내보내기·위임·해산).
fn membership(
    state: &mut WorldState,
    me: EntityId,
    action: ActionId,
    target: Option<&str>,
    at: u64,
) -> Result<Vec<PartyChange>, Rejection> {
    let result = match action {
        ActionId::PartyCreate => party::create(&mut state.parties, me),
        ActionId::PartyInvite => invite(state, me, target, at),
        ActionId::PartyAccept => party::accept(&mut state.parties, me, invite_id(target)?, at),
        ActionId::PartyDecline => party::decline(&mut state.parties, me, invite_id(target)?, at),
        ActionId::PartyLeave => party::leave(&mut state.parties, me),
        ActionId::PartyKick => {
            let member = member(state, target)?;
            party::kick(&mut state.parties, me, member)
        }
        ActionId::PartyTransfer => {
            let member = member(state, target)?;
            party::transfer(&mut state.parties, me, member)
        }
        _ => party::disband(&mut state.parties, me),
    };
    result.map_err(rejection)
}

/// 초대: 파티가 없으면 먼저 만든다 (한 요청이 한 번에 성립하거나 한 번에 거절된다).
fn invite(
    state: &mut WorldState,
    me: EntityId,
    target: Option<&str>,
    now_ms: u64,
) -> Result<Vec<PartyChange>, PartyError> {
    let to = invitee(state, target)?;
    let mut changes = Vec::new();
    if state.parties.party_of(me).is_none() {
        changes = party::create(&mut state.parties, me)?;
    }
    changes.extend(party::invite(&mut state.parties, me, to, now_ms)?);
    Ok(changes)
}

/// 초대할 사람: 이름 또는 캐릭터 참조.
fn invitee(state: &WorldState, target: Option<&str>) -> Result<EntityId, PartyError> {
    let target = target.ok_or(PartyError::NotAMember)?;
    let by_id = target
        .parse::<u64>()
        .ok()
        .filter(|&id| state.roster.contains(id));
    by_id
        .or_else(|| state.character_named(target))
        .map(EntityId)
        .ok_or(PartyError::NotAMember)
}

fn member(state: &WorldState, target: Option<&str>) -> Result<EntityId, Rejection> {
    target
        .and_then(|raw| raw.parse::<u64>().ok())
        .filter(|&id| state.roster.contains(id))
        .map(EntityId)
        .ok_or_else(|| Rejection::new(ErrorCode::TargetNotFound, "그런 캐릭터가 없다"))
}

fn invite_id(target: Option<&str>) -> Result<InviteId, Rejection> {
    target
        .and_then(|raw| raw.parse::<u64>().ok())
        .map(InviteId)
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "초대 번호가 필요하다"))
}

/// 규칙의 거절을 계약의 오류 코드로 (design/15).
fn rejection(error: PartyError) -> Rejection {
    let code = match error {
        PartyError::AlreadyInParty => ErrorCode::AlreadyInParty,
        PartyError::PartyFull => ErrorCode::PartyFull,
        PartyError::NotPartyLeader => ErrorCode::NotPartyLeader,
        PartyError::InviteExpired => ErrorCode::InviteExpired,
        PartyError::NotInParty
        | PartyError::InviteNotFound
        | PartyError::AlreadyInvited
        | PartyError::SelfTarget
        | PartyError::MoveInProgress
        | PartyError::NoOneToGo
        | PartyError::NotEligible => ErrorCode::InvalidAction,
        PartyError::NotAMember | PartyError::MoveNotFound => ErrorCode::TargetNotFound,
    };
    Rejection::new(code, error.to_string())
}

/// 시간이 만드는 변화를 반영한다: 초대 만료, 파티장 자동 위임, 오래 끊긴 멤버의 자동 탈퇴, 공동 이동 준비 확인 마감. 바뀔 것이 없으면 장부를 복제하지도 않는다.
/// 스케줄러 틱마다 월드 액터 안에서 부른다 (월드 하나에 한 번).
pub fn tick(state: &mut WorldState, now: ClockReading) {
    let now_ms = now.server_time_ms;
    if !due(&state.parties, now_ms) {
        return;
    }
    let before = state.parties.clone();
    let changes = party::tick(&mut state.parties, now_ms);
    notify::announce(state, &before, &changes);
    // 준비 확인 마감: 자동 탈퇴로 빠진 멤버는 이미 명단에서 지워졌다.
    for outcome in party::settle(&mut state.parties, now_ms) {
        notify::moves(state, &outcome.changes);
        if let Some(departure) = outcome.departure {
            travel::depart(state, now, departure);
        }
    }
}

/// 규칙의 `tick` 이 무언가 바꿀 수 있는가 (가벼운 선검사).
fn due(book: &PartyBook, now_ms: u64) -> bool {
    use living_world_domain::party::Presence;
    use living_world_rules::party::LEADER_GRACE_MS;
    let expired = book
        .invites
        .iter()
        .any(|invite| invite.expires_at_ms <= now_ms);
    expired
        || party::due(book, now_ms)
        || book.parties.iter().any(|party| {
            party.members.iter().any(|member| {
                matches!(member.presence, Presence::Offline { since_ms }
                    if now_ms.saturating_sub(since_ms) >= LEADER_GRACE_MS)
            })
        })
}

/// 캐릭터의 연결이 열렸다. 첫 연결이면 파티원에게 접속으로 보이고, 이전 연결은 밀려난다 (D-183).
pub fn connected(state: &mut WorldState, now_ms: u64) -> Lease {
    let id = state.roster.active();
    let attach = state.roster.connect(id);
    if attach.first {
        presence(state, id, now_ms, true);
    }
    attach.lease
}

/// 캐릭터의 연결이 닫혔다. 마지막 연결이면 파티원에게 오프라인으로 보이고 끊긴 시간을 센다.
pub fn disconnected(state: &mut WorldState, now_ms: u64) {
    let id = state.roster.active();
    if state.roster.disconnect(id) {
        presence(state, id, now_ms, false);
    }
}

fn presence(state: &mut WorldState, id: u64, now_ms: u64, online: bool) {
    let before = state.parties.clone();
    let who = EntityId(id);
    let changes = if online {
        set_online(&mut state.parties, who)
    } else {
        set_offline(&mut state.parties, who, now_ms)
    };
    notify::announce(state, &before, &changes);
}

/// 재시작 복원: 모든 멤버는 연결이 없으니 오프라인이다. 이미 끊겨 있던 멤버는 처음 끊긴 시각을 지키고, 아니면 저장 시각부터 센다
/// (서버가 꺼져 있던 시간도 끊긴 시간이라 30분을 넘으면 첫 틱이 자동 탈퇴시킨다).
pub fn restored(book: &mut PartyBook, saved_at_ms: u64) {
    let members: Vec<EntityId> = book
        .parties
        .iter()
        .flat_map(|party| party.members.iter().map(|member| member.character))
        .collect();
    for member in members {
        set_offline(book, member, saved_at_ms);
    }
}

/// WebSocket 연결이 열렸다: 요청자의 캐릭터에 연결을 하나 더하고 그 캐릭터 번호·자리표·첫 연결 여부를 돌려준다.
/// 같은 캐릭터의 이전 연결은 자리표로 밀려난 것을 안다.
///
/// # Errors
/// 남의 캐릭터면 `FORBIDDEN`, 액터가 멈췄으면 `Unavailable`.
pub async fn connect(
    seat: impl Into<Seat>,
    clock: Arc<dyn Clock>,
) -> Result<(u64, Lease, bool), WorldError> {
    let seat: Seat = seat.into();
    seat.run(move |state| {
        let id = state.roster.active();
        let first = !state.roster.is_connected(id);
        let lease = connected(state, clock.now().server_time_ms);
        (id, lease, first)
    })
    .await
}

/// WebSocket 연결이 닫혔다 (`connect` 가 돌려준 캐릭터). 그 캐릭터의 마지막 연결이었으면 `true`.
///
/// # Errors
/// 액터가 멈췄을 때.
pub async fn disconnect(
    store: &WorldStore,
    character: u64,
    clock: Arc<dyn Clock>,
) -> Result<bool, WorldError> {
    store
        .run_as(character, move |state| {
            disconnected(state, clock.now().server_time_ms);
            !state.roster.is_connected(character)
        })
        .await
}

#[cfg(test)]
mod tests;
