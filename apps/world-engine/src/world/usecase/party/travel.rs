//! 파티 공동 이동 (D-187, #131): 파티장 제안 → 실시간 30초 준비 확인 → 준비한 멤버가 함께 출발 → 가장 느린 멤버의 시간표로 이동.
//! 누가 가는지는 `rules::party` 가, 경로와 시간표는 `rules::movement::plan_party_move` 가 정하고 여기서는 둘을 잇는다.
//! 출발한 멤버는 각자 평범한 `Travel` 을 가진다 (이동 시작·도착·취소는 기존 이동 코드 그대로): 같은 시간표를 쓰는 멤버끼리가
//! 짝이고(`convoy`) 조우·도착 판정만 짝 중 첫 멤버가 한 번 굴린다. 짝은 따로 저장하지 않아 재시작해도 그대로다.

use living_world_domain::EntityId;
use living_world_domain::character::Character;
use living_world_domain::map::MapPoint;
use living_world_domain::party::{MoveId, MoveProposal, Party, PartyId};
use living_world_protocol::{
    ActionId, ActionRequest, ErrorCode, EventBody, MoveEnd, MoveMode, PartyMoveState, PartyMoveView,
};
use living_world_rules::movement::{
    MoveError, MovementMode, PartyPlan, Travel, plan_party_move, resting_point, slowest,
};
use living_world_rules::party::{self, Departure, Draft, MIN_GROUP, MoveOutcome};
use living_world_rules::perception::approach_reached;

use super::rejection;
use crate::clock::ClockReading;
use crate::world::roster::PersonalRef;
use crate::world::types::WorldState;
use crate::world::usecase::change::Rejection;
use crate::world::usecase::emit::emit;
use crate::world::usecase::{act, convoy, moves, nearby, stamina};

/// 제안 번호의 와이어 모습 (준비 확인 중).
fn proposal_id(id: MoveId) -> String {
    format!("pm_{}", id.0)
}

/// 출발한 이동의 번호: 출발 시각이 곧 이동의 정체라 저장 없이 되살릴 수 있다 (출발하면 번호가 바뀐다).
pub(in crate::world::usecase) fn departed_id(travel: &Travel) -> String {
    format!("pm_d{}", travel.departed_at.0)
}

fn parse_proposal(raw: Option<&str>) -> Result<MoveId, Rejection> {
    raw.and_then(|raw| raw.strip_prefix("pm_"))
        .and_then(|number| number.parse::<u64>().ok())
        .map(MoveId)
        .ok_or_else(|| Rejection::new(ErrorCode::TargetNotFound, "준비 확인이 이미 끝났다"))
}

/// `party_propose_move`: 파티장이 목적지를 제안한다. 함께 갈 수 있는 멤버(접속 중이고 파티장과 같은 자리의 쉬는 사람)로
/// 파티 이동 계획을 미리 짜 보고 길이 없으면 일반 이동과 같은 오류로 거절한다.
pub(super) fn propose(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<MoveOutcome, Rejection> {
    let me = EntityId(state.roster.active());
    let target = request
        .target
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "target(좌표)이 필요하다"))?;
    let candidates: Vec<EntityId> = party::open_party(&state.parties, me)
        .map_err(rejection)?
        .online()
        .map(|member| member.character)
        .collect();
    let eligible = eligible(state, me, candidates);
    if !eligible.contains(&me) {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            "지금은 파티 이동을 제안할 수 없다",
        ));
    }
    if eligible.len() < 2 {
        return Err(rejection(party::PartyError::NoOneToGo));
    }
    let mode = MovementMode::from(request.mode.unwrap_or_default());
    let plan = plan(state, &eligible, target, mode, now)?;
    let draft = Draft {
        target,
        run: mode == MovementMode::Run,
        speed_kmh: plan.travels[plan.slowest].average_speed_kmh(),
        slowest: eligible[plan.slowest],
        eligible,
    };
    party::propose(&mut state.parties, me, draft, now.server_time_ms).map_err(rejection)
}

/// `party_ready`: 준비 여부를 답한다. 접속 중인 답할 수 있는 멤버가 모두 준비하면 곧 출발 명단이 나온다.
pub(super) fn ready(
    state: &mut WorldState,
    now_ms: u64,
    request: &ActionRequest,
) -> Result<MoveOutcome, Rejection> {
    let me = EntityId(state.roster.active());
    let id = parse_proposal(request.target_id.as_deref())?;
    let ready = request.ready.unwrap_or(true);
    party::answer(&mut state.parties, me, id, ready, now_ms).map_err(rejection)
}

/// `party_split`: "따로 가기". 내 이동만 지금 보간 지점에서 멈추고 파티에는 남는다 (짝은 계속 간다).
pub(super) fn split(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<(), Rejection> {
    let not_together = || Rejection::new(ErrorCode::TargetNotFound, "함께 가는 이동이 아니다");
    let me = state.roster.active();
    let id = match &state.travel {
        Some(travel) if convoy::of(state, me).len() > 1 => departed_id(travel),
        _ => return Err(not_together()),
    };
    if request.target_id.as_deref() != Some(id.as_str()) {
        return Err(not_together());
    }
    let change = moves::cancel_move(state, now.game_time)?;
    act::apply_change(state, now, true, change);
    nearby::flush(state, now.game_time);
    emit(
        state,
        "따로 가기로 했다. 지금 자리에 남는다.".to_owned(),
        EventBody::PartyMoveEnded {
            move_id: id,
            reason: MoveEnd::Split,
        },
    );
    Ok(())
}

/// 끝난 준비 확인의 출발 명단대로 멤버를 출발시킨다. 그새 쉬지 않거나 자리가 달라진 멤버는 제자리에 남기고,
/// 길을 못 찾거나 갈 사람이 없으면 취소로 알린다.
pub(super) fn depart(state: &mut WorldState, now: ClockReading, departure: Departure) {
    let Departure {
        proposal,
        travellers,
        mut stayed,
    } = departure;
    let anchor = if travellers.contains(&proposal.proposed_by) {
        proposal.proposed_by
    } else {
        travellers[0]
    };
    let go = eligible(state, anchor, travellers.clone());
    stayed.extend(travellers.into_iter().filter(|id| !go.contains(id)));
    let mode = if proposal.run {
        MovementMode::Run
    } else {
        MovementMode::Walk
    };
    let members = party_members(state, proposal.party);
    let plan = if go.is_empty() {
        None
    } else {
        plan(state, &go, proposal.target, mode, now).ok()
    };
    let Some(plan) = plan else {
        let ended = EventBody::PartyMoveEnded {
            move_id: proposal_id(proposal.id),
            reason: MoveEnd::Cancelled,
        };
        announce(state, &members, "파티 이동이 취소되었다.", &ended);
        return;
    };
    let speed_kmh = plan.travels[plan.slowest].average_speed_kmh();
    let view = departed_view(
        state,
        &plan.travels[plan.slowest],
        proposal.proposed_by,
        go[plan.slowest],
        &go,
    );
    for (member, travel) in go.iter().zip(plan.travels) {
        state.with_character(member.0, |state| {
            state.investigating_until = None;
            let change = moves::started(state, travel);
            act::apply_change(state, now, true, change);
            nearby::flush(state, now.game_time);
        });
    }
    let departed = EventBody::PartyMoveDeparted {
        travel: view,
        stayed,
    };
    let text = format!("파티가 출발했다. 파티 속도는 평균 {speed_kmh:.1} km/h.");
    announce(state, &members, &text, &departed);
}

/// 파티원 모두에게 같은 이벤트를 남긴다 (이벤트 기록은 캐릭터마다라 그 캐릭터를 잠깐 활성으로 올린다).
pub(super) fn announce(state: &mut WorldState, members: &[EntityId], text: &str, body: &EventBody) {
    for member in members {
        state.with_character(member.0, |state| {
            emit(state, text.to_owned(), body.clone());
        });
    }
}

/// 파티의 멤버들 (가입 순서). 파티가 없으면 비어 있다.
pub(super) fn party_members(state: &WorldState, party: PartyId) -> Vec<EntityId> {
    state
        .parties
        .party(party)
        .map(|party| {
            party
                .members
                .iter()
                .map(|member| member.character)
                .collect()
        })
        .unwrap_or_default()
}

/// 준비 확인 중인 제안의 모습.
pub(super) fn proposal_view(state: &WorldState, proposal: &MoveProposal) -> PartyMoveView {
    PartyMoveView {
        move_id: proposal_id(proposal.id),
        state: PartyMoveState::ReadyCheck,
        target: proposal.target,
        target_name: place_at(state, proposal.target),
        proposed_by: proposal.proposed_by,
        mode: if proposal.run {
            MoveMode::Run
        } else {
            MoveMode::Walk
        },
        deadline_ms: Some(proposal.deadline_ms),
        ready: Some(proposal.ready.clone()),
        speed_kmh: proposal.speed_kmh,
        slowest: proposal.slowest,
        participants: None,
    }
}

/// 출발한 이동의 모습. `travel` 은 파티가 따르는 시간표다.
fn departed_view(
    state: &WorldState,
    travel: &Travel,
    proposed_by: EntityId,
    slowest: EntityId,
    participants: &[EntityId],
) -> PartyMoveView {
    let target = travel.destination();
    PartyMoveView {
        move_id: departed_id(travel),
        state: PartyMoveState::Departed,
        target,
        target_name: place_at(state, target),
        proposed_by,
        mode: MoveMode::from(travel.path.mode),
        deadline_ms: None,
        ready: None,
        speed_kmh: travel.average_speed_kmh(),
        slowest,
        participants: Some(participants.to_vec()),
    }
}

/// `viewer` 가 보는 파티의 공동 이동: 준비 확인 중이면 그 제안, 아니면 함께 가는 중인 이동 (없으면 `None`).
pub(super) fn view(state: &WorldState, party: &Party, viewer: u64) -> Option<PartyMoveView> {
    if let Some(proposal) = state.parties.move_of(party.id) {
        return Some(proposal_view(state, proposal));
    }
    let together = convoy::of(state, viewer);
    if together.len() < 2 {
        return None;
    }
    let travel = state.personal_of(viewer)?.travel.as_ref()?;
    let solo: Vec<Travel> = together
        .iter()
        .filter_map(|&id| state.personal_of(id)?.travel.as_ref().map(Travel::solo))
        .collect();
    let slowest = EntityId(together[slowest(&solo)?]);
    // 누가 제안했는지는 저장하지 않는다: 제안은 파티장만 하므로 파티장이 함께 가면 파티장, 아니면 맨 앞 멤버로 본다.
    let proposed_by = if together.contains(&party.leader.0) {
        party.leader
    } else {
        EntityId(together[0])
    };
    let participants: Vec<EntityId> = together.into_iter().map(EntityId).collect();
    Some(departed_view(
        state,
        travel,
        proposed_by,
        slowest,
        &participants,
    ))
}

/// 함께 갈 수 있는 멤버: `candidates` 중 지금 쉬고 있고 `anchor` 와 같은 자리에 선 사람 (입력 순서).
fn eligible(state: &WorldState, anchor: EntityId, candidates: Vec<EntityId>) -> Vec<EntityId> {
    let Some(at) = rest_point(state, anchor) else {
        return Vec::new();
    };
    candidates
        .into_iter()
        .filter(|&id| can_go(state, id) && rest_point(state, id) == Some(at))
        .collect()
}

/// 조우에서 시작하는 전투에 함께 나가는 캐릭터들 (D-188): 조우를 만난 `roller` 가 먼저, 이어 같은 파티의
/// 접속 중이고 쉬는 멤버 중 `roller` 와 접근 거리(0.5 km) 안에 선 사람 (가입 순서). 던전·파티 없음이면 혼자다.
pub(in crate::world::usecase) fn battle_members(state: &WorldState, roller: u64) -> Vec<u64> {
    let mut members = vec![roller];
    let Some(party) = state.parties.party_of(EntityId(roller)) else {
        return members;
    };
    let Some(at) = rest_point(state, EntityId(roller)) else {
        return members;
    };
    let in_dungeon = state
        .personal_of(roller)
        .is_some_and(|own| own.character.dungeon_run.is_some());
    if in_dungeon {
        return members;
    }
    members.extend(
        party
            .online()
            .map(|member| member.character)
            .filter(|&id| id.0 != roller && can_go(state, id))
            .filter(|&id| {
                rest_point(state, id).is_some_and(|point| approach_reached(point.distance(at)))
            })
            .map(|id| id.0),
    );
    members
}

/// 멤버가 지금 파티 이동에 나설 수 있는가: 이동·전투·던전 중이 아니다.
fn can_go(state: &WorldState, id: EntityId) -> bool {
    state.personal_of(id.0).is_some_and(|own| idle(&own))
}

fn idle(own: &PersonalRef<'_>) -> bool {
    own.travel.is_none()
        && own.battle.is_none()
        && !*own.engaging
        && own.character.dungeon_run.is_none()
}

/// 멤버가 서 있는 지점 (이동 중이면 `None`).
fn rest_point(state: &WorldState, id: EntityId) -> Option<MapPoint> {
    let own = state.personal_of(id.0)?;
    resting_point(&state.map, &own.character.position)
}

/// 목적지가 장소 좌표면 그 이름.
fn place_at(state: &WorldState, point: MapPoint) -> Option<String> {
    state
        .map
        .locations
        .iter()
        .find(|place| place.point == point)
        .map(|place| place.name.clone())
}

/// 멤버들의 파티 이동 계획 (스태미나는 지금 값으로). 멤버의 상태는 읽기만 한다.
fn plan(
    state: &mut WorldState,
    members: &[EntityId],
    target: MapPoint,
    mode: MovementMode,
    now: ClockReading,
) -> Result<PartyPlan, Rejection> {
    let characters: Vec<Character> = members
        .iter()
        .filter_map(|id| {
            state.with_character(id.0, |state| stamina::character_at(state, now.game_time))
        })
        .collect();
    plan_party_move(&state.map, &characters, target, mode, now.game_time)
        .map_err(|error: MoveError| Rejection::from(&error))
}

/// 파티 이동 후보 행동: 준비 확인 중이면 답할 수 있는 멤버에게 `party_ready`, 아니면 파티장에게 `party_propose_move`
/// (함께 갈 수 있는 접속 중인 파티원이 있을 때), 파티와 함께 가는 중이면 `party_split`.
pub(super) fn available(state: &WorldState, party: &Party, me: EntityId) -> Vec<ActionId> {
    let mut ids = Vec::new();
    match state.parties.move_of(party.id) {
        Some(proposal) if proposal.eligible.contains(&me) => ids.push(ActionId::PartyReady),
        Some(_) => {}
        None if party.is_leader(me) => {
            let candidates = party.online().map(|member| member.character).collect();
            let eligible = eligible(state, me, candidates);
            if eligible.len() >= MIN_GROUP && eligible.contains(&me) {
                ids.push(ActionId::PartyProposeMove);
            }
        }
        None => {}
    }
    if state.travel.is_some() && convoy::of(state, me.0).len() > 1 {
        ids.push(ActionId::PartySplit);
    }
    ids
}
