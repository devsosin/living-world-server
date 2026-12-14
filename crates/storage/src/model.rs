//! 저장 레코드. SQL 도 도메인 타입도 모른다: 월드 상태는 엔진이 만든 JSON 문서로 받는다.

use serde_json::Value;

/// 월드 한 개의 저장본: 시계·상태 문서·예약 작업·배회 개체 상태.
#[derive(Debug, Clone, PartialEq)]
pub struct PersistedWorld {
    /// 이 저장본에 반영된 마지막 이벤트 순번.
    pub last_seq: u64,
    pub state_version: u64,
    /// 저장 시점의 게임 시각(게임 초).
    pub game_time: u64,
    /// 실제 1초당 게임 초.
    pub time_scale: f64,
    /// 시계가 흐르는 중이었나 (전투 중 멈춤이면 `false`).
    pub clock_running: bool,
    /// 저장 시점의 실제 시각(Unix 밀리초). 재시작 때 꺼진 시간을 이것으로 잰다.
    pub saved_at_ms: u64,
    /// 엔진이 정한 상태 문서.
    pub state: Value,
    pub jobs: Vec<JobRecord>,
    pub roamers: Vec<RoamerRecord>,
    /// 세력·영토·사건 상태 (SRV-39). 문서의 모양은 엔진이 정한다.
    pub factions: Vec<DocRecord>,
    pub territories: Vec<DocRecord>,
    pub incidents: Vec<DocRecord>,
}

/// 키로 찾는 상태 문서 한 건 (세력·영토·사건). 목록 순서는 `ordinal` 이 지킨다.
#[derive(Debug, Clone, PartialEq)]
pub struct DocRecord {
    pub key: String,
    /// 사건 상태처럼 인덱스로 찾을 짧은 표식 (없으면 빈 문자열).
    pub tag: String,
    pub doc: Value,
}

/// 예약 작업 한 건. `(due, ordinal)` 순서로 처리한다.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobRecord {
    pub ordinal: u64,
    /// 만기 게임 시각(게임 초).
    pub due: u64,
    pub kind: String,
}

/// 배회 개체의 생존 상태.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoamerRecord {
    pub roamer_id: u32,
    /// 쓰러져 사라졌다면 재생 게임 시각.
    pub respawn_at: Option<u64>,
}
