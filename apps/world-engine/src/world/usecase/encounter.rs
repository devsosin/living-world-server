//! 이동 중 조우: 10 게임분 판정 작업을 예약·처리하고, 조우하면 경로 위에서 멈춰 조우를 시작한다.
//! 전투 런타임 연결은 server#18 이다. 여기서는 정지 위치와 `encounter_started` 까지만 만든다.

use living_world_domain::ids::EncounterTableId;
use living_world_domain::map::MapPoint;
use living_world_domain::roamer::RoamerKind;
use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{Encounter, EncounterSource, EventBody, MoveEnd, StateVersion};
use living_world_rules::encounter::PackPick;
use living_world_rules::movement::{
    Checkpoint, Travel, TravelKind, arrival_checkpoint, cancel, in_cooldown, next_checkpoint,
    roll_encounter_with,
};
use living_world_rules::random::RandomSource;

use super::contact::{self, Contact, Place};
use super::convoy;
use super::emit::emit;
use super::trip_stats::{self, TripEnd};
use super::{engage, nearby, party, recovery, resume, stamina, text, travel_log};
use crate::world::faction::danger_bonuses;
use crate::world::scheduler::JobKind;
use crate::world::types::WorldState;

/// 이동 중인 계획의 `after` 뒤 첫 판정을 예약한다. 마지막 조각(도착 시점)은 도착 작업이 굴리므로
/// 예약하지 않는다. 이동 중이 아니면 아무것도 하지 않는다.
pub(super) fn schedule_next_check(state: &mut WorldState, after: GameTime) {
    let Some(travel) = &state.travel else {
        return;
    };
    if let Some(checkpoint) = next_checkpoint(travel, after).filter(|cp| !cp.is_final) {
        state.jobs.schedule(checkpoint.at, JobKind::EncounterCheck);
    }
}

/// 판정 작업 처리: 조우하면 판정 시각의 경로 위 지점에서 멈추고 도착·남은 판정 작업을 지운다.
/// 아니면 다음 판정을 예약한다. 낡은 예약(이미 취소·도착한 이동)은 무시한다.
pub(super) fn check(state: &mut WorldState, due: GameTime) {
    let Some(travel) = state.travel.clone() else {
        return;
    };
    let Some(checkpoint) = next_checkpoint(&travel, GameTime(due.0.saturating_sub(1)))
        .filter(|cp| !cp.is_final && cp.at == due)
    else {
        return;
    };
    // 파티가 함께 가면 판정은 파티 단위로 한 번이다: 짝 중 첫 멤버만 굴리고 다음 판정은 짝 모두에게 건다.
    let together = convoy::of(state, state.character.id.0);
    if together.first() != Some(&state.character.id.0) {
        return;
    }
    // 판정 시각까지 지나온 길의 서술을 먼저 남긴다 (조우로 멈춰도 거기까지는 지나왔다).
    travel_log::evaluate(state, checkpoint.at);
    // 개체 접촉(접근 확정·먼저 발견) → 기습 순. 쿨다운은 먼저 발견·기습만 건너뛴다(난수도 쓰지 않는다).
    let point = travel.sample(checkpoint.at).point;
    let found =
        contact::find(state, point, checkpoint.at).or_else(|| ambush(state, &travel, &checkpoint));
    let Some(found) = found else {
        nearby::request(state, false);
        for member in together {
            state.with_character(member, |state| schedule_next_check(state, due));
        }
        return;
    };
    let Ok(stop) = cancel(&travel, checkpoint.at) else {
        return;
    };
    stop_travel(state, &travel, checkpoint.at, stop.position);
    // 같이 가던 파티원도 같은 자리에서 멈춘다 (조우는 판정을 굴린 멤버가 받는다).
    for member in together.into_iter().skip(1) {
        state.with_character(member, |state| stop_with_party(state, checkpoint.at));
    }
    state.state_version = StateVersion(state.state_version.0 + 1);
    // 아주 낮은 HP 로 기습·먼저 발견을 만나면 전투 없이 접촉 전에 멈춘다 (D-024). 접근은 플레이어가 고른 접촉이라 그대로다.
    if found.source != EncounterSource::Approach
        && resume::pause_before_contact(state, checkpoint.at)
    {
        trip_stats::ended(&travel, checkpoint.at, TripEnd::LowHpPause);
        return;
    }
    trip_stats::ended(&travel, checkpoint.at, TripEnd::Encounter(found.source));
    // 노선 위에서 멈추면 `position`(경로 위 정지), 지점 이동이면 `point`(멈춘 좌표).
    let stopped = match travel.kind {
        TravelKind::Route { .. } => (Some(state.character.position.clone()), None),
        TravelKind::Free => (None, Some(stop.point)),
    };
    record(state, checkpoint.at, found, Some(stopped));
}

/// 이동을 `at` 에 멈춘다: 스태미나를 확정하고 이동·예약을 지우고 정지 위치를 올린다.
fn stop_travel(state: &mut WorldState, travel: &Travel, at: GameTime, position: Position) {
    stamina::settle(state, at);
    // 전투 뒤 이어 갈 때 이 수단(달리다 바닥나 걷기로 돌아왔으면 걷기)으로 다시 간다.
    if let Some(resume) = &mut state.resume {
        resume.mode = travel.mode_at(at);
    }
    state.jobs.cancel(JobKind::ModeSwitch);
    state.jobs.cancel(JobKind::MoveArrival);
    state.jobs.cancel(JobKind::EncounterCheck);
    state.travel = None;
    state.approach = None;
    state.character.position = position;
    nearby::request(state, true);
}

/// 파티 조우로 같이 가던 멤버의 이동이 멈춘다: 지나온 길의 서술을 남기고 그 자리에 선다.
fn stop_with_party(state: &mut WorldState, at: GameTime) {
    let Some(travel) = state.travel.clone() else {
        return;
    };
    travel_log::evaluate(state, at);
    let Ok(stop) = cancel(&travel, at) else {
        return;
    };
    stop_travel(state, &travel, at, stop.position);
    trip_stats::ended(&travel, at, TripEnd::PartyEncounter);
    emit(
        state,
        text::party_stopped(),
        EventBody::PartyMoveEnded {
            move_id: party::departed_id(&travel),
            reason: MoveEnd::Encounter,
        },
    );
}

/// 도착 지점의 마지막 판정: 접근 확정·먼저 발견·기습 순. 접근은 도착으로 끝난다.
pub(super) fn arrival_contact(state: &mut WorldState, travel: &Travel) -> Option<Contact> {
    let found = contact::find(state, travel.destination(), travel.arrives_at());
    state.approach = None;
    found.or_else(|| {
        let checkpoint = arrival_checkpoint(travel)?;
        ambush(state, travel, &checkpoint)
    })
}

/// 도착 때 나온 조우를 기록한다 (위치는 이미 도착지다).
pub(super) fn start_at_arrival(state: &mut WorldState, at: GameTime, found: Contact) {
    record(state, at, found, None);
}

/// 개체 없는 기습: 쿨다운 중이면 굴리지 않는다. 경로 위험도 난수로 일시적 무리를 만든다.
fn ambush(state: &mut WorldState, travel: &Travel, checkpoint: &Checkpoint) -> Option<Contact> {
    if in_cooldown(state.encounter_cooldown_until, checkpoint.at) {
        return None;
    }
    let bonuses = danger_bonuses(&state.politics);
    let table = roll_encounter_with(&state.map, travel, checkpoint, &bonuses, &mut state.rng)?;
    let point = travel.sample(checkpoint.at).point;
    let place = contact::place_at(state, point);
    let encounter = draw_encounter(state, &table, place)?;
    Some(Contact {
        encounter,
        source: EncounterSource::Ambush,
        roamer: None,
    })
}

/// 조우를 상태에 올리고 `encounter_started` 를 남긴다. 이동 중 조우면 멈춘 위치를 함께 싣는다.
fn record(
    state: &mut WorldState,
    at: GameTime,
    found: Contact,
    stopped: Option<(Option<Position>, Option<MapPoint>)>,
) {
    let Contact {
        encounter,
        source,
        roamer,
    } = found;
    // 전투가 이 시점의 HP·MP 로 시작한다: 그 사이 자연 회복을 확정해 둔다.
    recovery::commit(state, at);
    let npc = roamer.is_some_and(|id| {
        state
            .roamers
            .iter()
            .any(|r| r.id == id && r.kind != RoamerKind::MonsterGroup)
    });
    let text = text::encounter_started(&encounter.name);
    let (position, point) = stopped.unwrap_or((None, None));
    state.encounter = Some(encounter.clone());
    state.contact = roamer;
    state.append_event(
        text,
        EventBody::EncounterStarted {
            encounter,
            source: Some(source),
            roamer_id: roamer.map(nearby::roamer_ref),
            dungeon_room: None,
            npc,
            position,
            point,
        },
    );
    engage::request(state);
}

/// 테이블에서 가중치대로 종 하나를 뽑아 조우 상대를 만든다 (테이블·종이 목록에 없으면 `None`).
fn draw_encounter(
    state: &mut WorldState,
    table: &EncounterTableId,
    place: Place,
) -> Option<Encounter> {
    let entries = &state.catalog.table(table)?.entries;
    let total: u32 = entries.iter().map(|entry| entry.weight).sum();
    if total == 0 {
        return None;
    }
    let mut pick = state.rng.next_unit() * f64::from(total);
    let chosen = entries.iter().find(|entry| {
        pick -= f64::from(entry.weight);
        pick < 0.0
    })?;
    let species = chosen.species.clone();
    let pack_roll = state.rng.next_unit();
    contact::spawn(state, &species, place, PackPick::Roll(pack_roll))
}
