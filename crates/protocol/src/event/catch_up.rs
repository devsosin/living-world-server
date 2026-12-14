//! "자리를 비운 동안" 요약 `catch_up_completed` (D-019): 재시작 따라잡기나 긴 부재 뒤 재접속에 한 번 낸다.
//! 모든 일이 아니라 중요한 것만(상한 5개), 중요도순이다. `state_version` 은 오르지 않는다(요약은 서술이다).

use serde::{Deserialize, Serialize};

use crate::version::EventSeq;

/// 요약이 나온 계기. 클라이언트가 모르는 값이면 `text` 만 보여 준다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CatchUpReason {
    /// 엔진 재시작 뒤 오프라인 따라잡기.
    Restart,
    /// 접속이 모두 끊겼다가 긴 시간 뒤 다시 접속했다.
    Reconnect,
}

/// 하이라이트 종류. 모르는 값은 `other` 로 읽히고 클라이언트는 `text` 만 보여 준다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HighlightKind {
    LevelUp,
    ExpGained,
    BattleWon,
    BattleLost,
    BattleFled,
    BattleDraw,
    UnitJoined,
    Arrived,
    EncounterWaiting,
    WorldEventStarted,
    WorldEventResolved,
    TerritoryChanged,
    WarEnded,
    #[serde(other)]
    Other,
}

/// 중요한 일 하나.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Highlight {
    pub kind: HighlightKind,
    /// 서버 템플릿 문장.
    pub text: String,
    /// 중요도 0~100 (클라이언트는 정렬에 쓰지 않아도 된다: 목록이 이미 중요도순이다).
    pub importance: u8,
    /// 근거가 된 이벤트 순번 (이벤트가 없는 변화(레벨·경험치)는 생략).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seq: Option<EventSeq>,
}

/// `catch_up_completed` 본문.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatchUp {
    pub reason: CatchUpReason,
    /// 자리를 비운 동안 흐른 게임 시간 (게임 초).
    pub away_game_seconds: u64,
    /// 이 요약이 덮는 첫 이벤트 순번 (그 사이 일은 이벤트 조회로 본다).
    pub from_seq: EventSeq,
    /// 중요도순(같으면 시간순) 최대 5개.
    pub highlights: Vec<Highlight>,
    /// 중요해서 뽑혔지만 상한 때문에 빠진 개수 (없으면 생략).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub omitted: u32,
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}
