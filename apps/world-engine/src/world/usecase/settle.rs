//! 예약 작업 처리: 완료 시각이 된 이동 도착을 일반 행동과 같은 확정 경로(버전 증가·이벤트)로 확정한다.

use std::sync::Arc;

use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{EventBody, StateVersion};
use living_world_rules::movement::{Travel, TravelKind};

use super::trip_stats::{self, TripEnd};
use super::{
    auto_train, convoy, encounter, explore, mode, nearby, rest, special, stamina, text, travel_log,
    upkeep, view,
};
use crate::clock::Clock;
use crate::world::errors::WorldError;
use crate::world::faction;
use crate::world::repository::WorldStore;
use crate::world::scheduler::{JobKind, ScheduledJob};
use crate::world::types::WorldState;
use crate::world::war;

/// 스케줄러가 액터에 보내는 명령: 지금까지 만기가 된 작업을 처리하고 다음 만기 시각을 돌려준다.
pub(in crate::world) async fn settle(
    store: &WorldStore,
    clock: Arc<dyn Clock>,
) -> Result<Option<GameTime>, WorldError> {
    store
        .run(move |state| settle_due(state, clock.now().game_time))
        .await
}

/// `now` 까지 만기가 된 작업을 만기 순으로 처리한다. 다음 만기 시각을 돌려준다.
/// 행동·스냅샷도 먼저 이것을 불러, 스케줄러가 늦어도 요청이 낡은 위치를 보지 않는다.
pub(in crate::world) fn settle_due(state: &mut WorldState, now: GameTime) -> Option<GameTime> {
    // 지휘 슬롯 상한은 플레이어 레벨을 따른다 (D-034 A). 레벨이 오른 뒤 첫 요청·정산에서 맞춘다.
    state.army.set_level(state.character.level);
    // 활동 처리·의뢰의 하루 장부가 읽는 지금의 게임 시각.
    state.activity_time = now;
    // 다른 캐릭터의 작업을 처리하러 옮겨 가도 끝나면 이 요청의 캐릭터로 돌아온다.
    let home = state.roster.active();
    while let Some(ScheduledJob {
        due, kind, owner, ..
    }) = state.jobs.pop_due(now)
    {
        // 개인 작업은 그 캐릭터가, 월드 공유 작업은 기본 캐릭터가 활성인 채로 처리한다.
        let target = owner.unwrap_or_else(|| state.roster.primary());
        if !state.activate(target) {
            // 명부에서 사라진 캐릭터의 낡은 예약.
            continue;
        }
        match kind {
            JobKind::MoveArrival => arrive(state),
            JobKind::EncounterCheck => encounter::check(state, due),
            JobKind::NearbyRefresh => nearby::refresh(state, due, now),
            JobKind::ModeSwitch => mode::on_switch(state, due),
            JobKind::RestEnd => rest::complete(state, due),
            JobKind::FactionTick => faction::tick(state, due),
            // 전쟁 단계 (SRV-41): 만기가 된 전쟁을 한 단계씩 푼다. 사건 단계 전환은 아직 처리기가 없어 꺼내기만 한다.
            JobKind::WarStage => war::run(state, due),
            JobKind::EventStage => {}
            JobKind::UpkeepTick => upkeep::run(state, due),
            JobKind::ExplorationTick => explore::tick(state, due, now),
            JobKind::AutoTrainTick => auto_train::tick(state, due, now),
        }
    }
    state.activate(home);
    // 도착·정지·시간 경과로 달라진 특수 행동 후보를 알리고 사라진 것의 기록을 지운다 (D-099).
    special::refresh(state, now);
    // 만기 작업이 여러 개 지나갔어도 주변 갱신은 최신 시각으로 한 번만 나간다.
    nearby::flush(state, now);
    state.jobs.next_due()
}

/// 도착 확정: 위치를 목적지로, `state_version` + 1, `move_completed`, 조우가 나오면 `encounter_started`.
/// 파티가 함께 가고 있으면 도착 판정은 파티 단위로 한 번이다: 짝 중 첫 멤버가 굴리고(조우도 그 멤버가 받는다)
/// 같이 도착한 파티원은 판정 없이 함께 도착한다.
fn arrive(state: &mut WorldState) {
    let party = convoy::of(state, state.character.id.0);
    if party.first() != Some(&state.character.id.0) {
        return;
    }
    arrive_member(state, true);
    for member in party.into_iter().skip(1) {
        state.with_character(member, |state| arrive_member(state, false));
    }
}

/// 캐릭터 한 명의 도착 확정. `roll` 이 거짓이면 도착 지점 접촉·기습을 굴리지 않는다.
fn arrive_member(state: &mut WorldState, roll: bool) {
    // 도착 직전까지 지나온 길의 서술을 도착 이벤트보다 먼저 남긴다.
    if let Some(arrives_at) = state.travel.as_ref().map(Travel::arrives_at) {
        travel_log::evaluate(state, arrives_at);
    }
    stamina::settle(
        state,
        state
            .travel
            .as_ref()
            .map_or(GameTime(0), Travel::arrives_at),
    );
    let Some(travel) = state.travel.take() else {
        // 취소·조우로 이미 멈춘 이동의 낡은 예약: 할 일이 없다.
        return;
    };
    state.resume = None;
    nearby::request(state, true);
    let found = if roll {
        encounter::arrival_contact(state, &travel)
    } else {
        state.approach = None;
        None
    };
    trip_stats::ended(
        &travel,
        travel.arrives_at(),
        TripEnd::Arrived(found.as_ref().map(|found| found.source)),
    );
    state.jobs.cancel(JobKind::EncounterCheck);
    let (position, location, point, text) = match &travel.kind {
        TravelKind::Route { to, .. } => (
            Position::AtNode {
                location: to.clone(),
            },
            Some(to.clone()),
            None,
            text::move_completed(&view::place_name(state, to)),
        ),
        TravelKind::Free => {
            let target = travel.destination();
            // 장소 좌표에 정확히 닿으면 그 장소에 도착한 것이다 (이후 장소 이동을 이어 갈 수 있다).
            match state
                .map
                .locations
                .iter()
                .find(|place| place.point == target)
            {
                Some(place) => (
                    Position::AtNode {
                        location: place.id.clone(),
                    },
                    Some(place.id.clone()),
                    None,
                    text::move_completed(&place.name),
                ),
                None => {
                    let text = text::point_move_completed(&view::point_phrase(state, target));
                    (
                        Position::AtPoint { point: target },
                        None,
                        Some(target),
                        text,
                    )
                }
            }
        }
    };
    state.character.position = position;
    state.state_version = StateVersion(state.state_version.0 + 1);
    state.append_event(text, EventBody::MoveCompleted { location, point });
    if let Some(found) = found {
        encounter::start_at_arrival(state, travel.arrives_at(), found);
    }
}
