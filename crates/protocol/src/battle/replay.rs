//! 전투 다시 보기 계약 (SRV-151, design/31): 저장 본문과 기록 목록.
//!
//! 재생 본문(`GET /api/battles/{battle_id}/replay`)은 [`BattleReplay`] 를 JSON 으로 만들어 zstd 로 압축한 것이다.
//! 틱마다 `battle_delta` 와 같은 컴팩트 델타를 쌓고, 25틱마다 전 유닛 상태(키프레임)를 따로 둔다.
//! 시드·명령 로그는 서버 전용이라 여기에 없다 (D-095 C).

use serde::{Deserialize, Serialize};

use super::delta::BattleDelta;
use super::end::BattleResult;
use super::id::BattleId;
use super::start::{BattlePlace, BattleStartInfo};

/// 기록 형식 번호. 형식이 바뀌면 올리고, 클라이언트는 아는 번호만 재생한다.
pub const REPLAY_FORMAT_VERSION: u32 = 1;

/// 키프레임 간격(틱). 스크러버는 가장 가까운 키프레임에서 델타를 이어 적용한다.
pub const REPLAY_KEYFRAME_INTERVAL: u32 = 25;

/// 재생 본문 (압축 전). `start` 로 정적 정보를 얻고 `start.units` 의 순서가 델타의 `slot` 이다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BattleReplay {
    pub start: BattleStartInfo,
    /// 틱 0(시작 위치)과 `REPLAY_KEYFRAME_INTERVAL` 의 배수 틱마다 전 유닛 상태를 담은 델타. `events` 는 비어 있다.
    pub keyframes: Vec<BattleDelta>,
    /// 틱 1 부터 마지막 틱까지 틱마다 하나 (바뀐 것이 없어도 틱 번호는 있다).
    pub deltas: Vec<BattleDelta>,
}

/// 기록 목록의 한 건.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BattleRecordSummary {
    pub battle_id: BattleId,
    /// 전투가 끝난 실시간 (유닉스 밀리초).
    pub ended_at_ms: i64,
    pub result: BattleResult,
    /// 한 줄 요약 (예: "승리 · 12 대 20 · 87틱").
    pub summary: String,
    pub units: u32,
    pub ticks: u32,
    /// 보스·던전 보스 방·대규모 전투 (보호 슬롯 대상).
    pub highlight: bool,
    /// 압축된 본문의 바이트 수.
    pub size_bytes: u64,
    pub rule_version: u32,
    pub format_version: u32,
    /// 지금 서버의 규칙 버전과 다르면 `true`: 기록은 그때 보낸 그대로 재생되지만 지금 규칙과 결과가 다를 수 있다.
    pub rule_outdated: bool,
    /// 전투가 벌어진 곳 (플레이 로그의 `battle_ended.place` 와 같다). 모르면 생략한다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<BattlePlace>,
}

/// `GET /api/characters/{id}/battles` 응답: 최신순.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BattleRecordList {
    pub battles: Vec<BattleRecordSummary>,
    /// 지금 서버의 규칙 버전.
    pub current_rule_version: u32,
    /// 다음 쪽의 `before` 값. 마지막 쪽이면 생략한다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_before: Option<BattleId>,
}

/// `GET /api/characters/{id}/battles?limit=&before=` 질의.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct BattleRecordQuery {
    pub limit: Option<u32>,
    /// 이 전투 ID 보다 오래된 것만.
    pub before: Option<u64>,
}
