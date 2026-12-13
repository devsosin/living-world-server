//! 이동 서술 (D-013): 이동 중 서버 상태에서 읽은 사실만 한 줄씩 `narration` 이벤트로 남긴다.
//! `seq` 는 오르고 `state_version` 은 오르지 않는다. 빈도 제한은 게임 시간 기준이라 배속과 무관하다.
//! 계기는 게임 2분 간격으로 살핀다 — 판정 시점(10분)과 달리 지형·장소 경계를 놓치지 않는다.

use living_world_domain::map::Bearing;
use living_world_domain::time::{GameTime, SECONDS_PER_MINUTE};
use living_world_protocol::EventBody;
use living_world_rules::movement::Travel;

use super::nearby;
use super::travel_triggers::{Line, Mark, Moment, first_line};
use crate::world::constants::{TRAVEL_LINE_GAP_MINUTES, TRAVEL_SAMPLE_MINUTES};
use crate::world::types::WorldState;

/// 이동이 시작됐다: 지금의 지형·시간대를 "이미 아는 것" 으로 기록한다 (이동 상태를 올린 뒤 부른다).
pub(super) fn begin(state: &mut WorldState, now: GameTime) {
    let Some(travel) = &state.travel else {
        return;
    };
    let terrain = state.map.terrain.terrain_at(travel.sample(now).point);
    state.travel_log.begin_walk(now, terrain);
}

/// 지난번 살핀 시각부터 `until` 까지의 계기를 훑어 서술을 남긴다. 이동이 끝나면 다시 부르지 않는다.
pub(super) fn evaluate(state: &mut WorldState, until: GameTime) {
    let Some(travel) = state.travel.clone() else {
        return;
    };
    let Some(from) = state.travel_log.walk.checked_until else {
        return;
    };
    let until = until.min(travel.arrives_at());
    let step = TRAVEL_SAMPLE_MINUTES * SECONDS_PER_MINUTE;
    let mut at = from.0;
    while at < until.0 {
        at = (at + step).min(until.0);
        narrate_at(state, &travel, GameTime(at));
    }
    state.travel_log.walk.checked_until = Some(until.max(from));
}

fn narrate_at(state: &mut WorldState, travel: &Travel, at: GameTime) {
    let last = state.travel_log.last_line;
    let gap = TRAVEL_LINE_GAP_MINUTES * SECONDS_PER_MINUTE;
    if last.is_some_and(|last| at.0 < last.0 + gap) {
        return;
    }
    let Some(perception) = nearby::perceive_at(state, at) else {
        return;
    };
    let point = travel.sample(at).point;
    let before = travel
        .sample(GameTime(
            at.0.saturating_sub(TRAVEL_SAMPLE_MINUTES * SECONDS_PER_MINUTE),
        ))
        .point;
    let heading = (point.distance(before) > f64::EPSILON).then(|| Bearing::between(before, point));
    let line = first_line(&Moment {
        state,
        travel,
        at,
        point,
        heading,
        perception: &perception,
    });
    if let Some(line) = line {
        say(state, line, at);
    }
}

/// 서술 이벤트를 남기고 장부에 적는다 (`state_version` 은 그대로).
fn say(state: &mut WorldState, line: Line, at: GameTime) {
    let trigger = line.narration.trigger;
    let log = &mut state.travel_log;
    log.last_line = Some(at);
    log.walk.lines += 1;
    log.last_variant.insert(trigger, line.variant);
    match line.mark {
        Mark::Terrain(terrain) => {
            log.walk.announced_terrain = Some(terrain);
            log.last_by_trigger.insert(trigger, at);
        }
        Mark::Phase(phase, day) => {
            log.walk.announced_phase = Some(phase);
            log.phase_days.insert(phase, day);
        }
        Mark::Landmark(id) => {
            log.walk.landmarks.insert(id);
        }
        Mark::Traveller(id) => {
            log.travellers.insert(id, at);
        }
        Mark::Sign => {
            log.last_by_trigger.insert(trigger, at);
        }
        Mark::Progress(done) => log.walk.progress_lines = done,
    }
    let text = line.narration.text.clone();
    state.events.append(
        state.state_version,
        text,
        EventBody::Narration(line.narration),
    );
}
