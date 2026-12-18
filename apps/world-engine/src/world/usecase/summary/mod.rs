//! "자리를 비운 동안" 요약 (D-019): 비운 사이 쌓인 이벤트에서 중요한 것만 골라 `catch_up_completed` 하나로 남긴다.
//! 재시작 따라잡기 뒤(`summarize`)와 긴 부재 뒤 재접속(`presence`)이 같은 길을 쓴다.

mod presence;
mod rank;
mod text;

use std::collections::BTreeMap;

use living_world_domain::time::GameTime;
use living_world_protocol::{CatchUp, CatchUpReason, EventBody};

use crate::world::constants::SUMMARY_HIGHLIGHT_LIMIT;
use crate::world::types::{AwayMark, WorldState};

pub use presence::{note_away, welcome_back};

/// 지금 상태를 기준 표식으로 삼는다.
pub fn mark(state: &WorldState, now: GameTime) -> AwayMark {
    AwayMark {
        seq: state.events.last_seq(),
        time: now,
        level: state.character.level,
        exp: state.character.exp,
    }
}

/// 모든 캐릭터의 지금 기준 표식 (재시작 따라잡기 전에 잡는다).
pub fn mark_all(state: &mut WorldState, now: GameTime) -> BTreeMap<u64, AwayMark> {
    let mut marks = BTreeMap::new();
    state.for_each_character(|state| {
        marks.insert(state.character.id.0, mark(state, now));
    });
    marks
}

/// `marks` 가 있는 캐릭터마다 그 뒤의 일을 요약한다 (캐릭터마다 자기 기록에서 센다).
pub fn summarize_all(
    state: &mut WorldState,
    marks: &BTreeMap<u64, AwayMark>,
    reason: CatchUpReason,
    now: GameTime,
) {
    state.for_each_character(|state| {
        if let Some(&from) = marks.get(&state.character.id.0) {
            summarize(state, from, reason, now);
        }
    });
}

/// `from` 이후의 일을 요약한 이벤트를 남긴다. 중요한 일이 없으면 아무것도 남기지 않고 `false`.
/// 상태 변경이 아니라 서술이라 `state_version` 은 오르지 않는다 (`seq` 만 오른다).
pub fn summarize(
    state: &mut WorldState,
    from: AwayMark,
    reason: CatchUpReason,
    now: GameTime,
) -> bool {
    let mut ranked = rank::highlights(state, &from);
    if ranked.is_empty() {
        return false;
    }
    let omitted = ranked.len().saturating_sub(SUMMARY_HIGHLIGHT_LIMIT);
    ranked.truncate(SUMMARY_HIGHLIGHT_LIMIT);
    let away = now.0.saturating_sub(from.time.0);
    let line = text::summary(away, ranked.len() + omitted);
    let body = EventBody::CatchUpCompleted(CatchUp {
        reason,
        away_game_seconds: away,
        from_seq: living_world_protocol::EventSeq(from.seq.0 + 1),
        highlights: ranked,
        omitted: u32::try_from(omitted).unwrap_or(u32::MAX),
    });
    state.append_event(line, body);
    true
}
