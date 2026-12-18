//! 하이라이트 후보를 뽑아 중요도순으로 세운다 (D-019). 중요도는 고정 표(가설)이고 같은 입력이면 같은 결과다.
//! 제외: 이동 시작·서술·주변·사건 진행·진행 중인 전쟁 보고·전투 시작.

use std::cmp::Reverse;

use living_world_protocol::{
    BattleResult, EventBody, EventSeq, Highlight, HighlightKind, WarStatus, WorldEvent,
};

use crate::world::types::{AwayMark, WorldState};
use crate::world::usecase::josa::{attach, i_ga};

const LEVEL_UP: u8 = 90;
const BATTLE_LOST: u8 = 85;
const TERRITORY_CHANGED: u8 = 80;
const WORLD_EVENT_RESOLVED: u8 = 80;
const BATTLE_WON_WITH_TAME: u8 = 80;
const BATTLE_WON: u8 = 75;
const WAR_ENDED: u8 = 70;
const UNIT_JOINED: u8 = 65;
const BATTLE_FLED: u8 = 60;
const EXP_GAINED: u8 = 55;
const ARRIVED: u8 = 50;
const ENCOUNTER_WAITING: u8 = 45;
const WORLD_EVENT_STARTED: u8 = 40;
const BATTLE_DRAW: u8 = 40;

/// `from` 이후의 후보를 중요도 내림차순(같으면 시간순, 이벤트 없는 변화는 맨 뒤)으로 돌려 준다.
pub(super) fn highlights(state: &WorldState, from: &AwayMark) -> Vec<Highlight> {
    let events = state.events.since(from.seq);
    let mut found: Vec<Highlight> = events.iter().filter_map(from_event).collect();
    keep_last(&mut found, HighlightKind::Arrived);
    // 아직 풀리지 않은 조우는 마지막 것 하나만 알린다.
    if let (Some(encounter), Some(last)) = (
        state.encounter.as_ref(),
        events
            .iter()
            .rev()
            .find(|e| matches!(e.body, EventBody::EncounterStarted { .. })),
    ) {
        found.push(Highlight {
            kind: HighlightKind::EncounterWaiting,
            text: format!("{} 앞을 막고 있다.", attach(&encounter.name, i_ga)),
            importance: ENCOUNTER_WAITING,
            seq: Some(last.seq),
        });
    }
    found.extend(growth(state, from));
    found.sort_by_key(|h| (Reverse(h.importance), h.seq.map_or(u64::MAX, |s| s.0)));
    found
}

/// 같은 종류가 여럿이면 마지막 하나만 둔다.
fn keep_last(found: &mut Vec<Highlight>, kind: HighlightKind) {
    let last = found.iter().rposition(|h| h.kind == kind);
    let mut index = 0;
    found.retain(|h| {
        let keep = h.kind != kind || Some(index) == last;
        index += 1;
        keep
    });
}

fn growth(state: &WorldState, from: &AwayMark) -> Option<Highlight> {
    let character = &state.character;
    if character.level > from.level {
        return Some(Highlight {
            kind: HighlightKind::LevelUp,
            text: format!(
                "레벨이 {}에서 {}(으)로 올랐다.",
                from.level, character.level
            ),
            importance: LEVEL_UP,
            seq: None,
        });
    }
    (character.exp > from.exp).then(|| Highlight {
        kind: HighlightKind::ExpGained,
        text: format!("경험치를 {} 얻었다.", character.exp - from.exp),
        importance: EXP_GAINED,
        seq: None,
    })
}

fn from_event(event: &WorldEvent) -> Option<Highlight> {
    let (kind, importance) = match &event.body {
        EventBody::BattleEnded(info) => match &info.result {
            BattleResult::Victory { .. } if !info.tamed.is_empty() => {
                (HighlightKind::BattleWon, BATTLE_WON_WITH_TAME)
            }
            BattleResult::Victory { .. } => (HighlightKind::BattleWon, BATTLE_WON),
            BattleResult::Defeat { .. } => (HighlightKind::BattleLost, BATTLE_LOST),
            BattleResult::Fled => (HighlightKind::BattleFled, BATTLE_FLED),
            BattleResult::Draw => (HighlightKind::BattleDraw, BATTLE_DRAW),
        },
        EventBody::UnitEnlisted { .. } => (HighlightKind::UnitJoined, UNIT_JOINED),
        EventBody::UnitLevelUp { .. } => (HighlightKind::ExpGained, EXP_GAINED),
        EventBody::MoveCompleted { .. } => (HighlightKind::Arrived, ARRIVED),
        EventBody::WorldEventStarted { .. } => {
            (HighlightKind::WorldEventStarted, WORLD_EVENT_STARTED)
        }
        EventBody::WorldEventResolved { .. } => {
            (HighlightKind::WorldEventResolved, WORLD_EVENT_RESOLVED)
        }
        EventBody::TerritoryChanged { .. } => (HighlightKind::TerritoryChanged, TERRITORY_CHANGED),
        EventBody::WarReport {
            status: WarStatus::Ended,
            ..
        } => (HighlightKind::WarEnded, WAR_ENDED),
        _ => return None,
    };
    Some(Highlight {
        kind,
        text: event.text.clone(),
        importance,
        seq: Some(EventSeq(event.seq.0)),
    })
}
