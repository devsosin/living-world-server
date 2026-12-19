//! 실시간 틱 전투 계약 (design/15 "전투 프레임"·"전투 입력", server#17).
//!
//! - 시작·종료([`BattleStartInfo`], [`BattleEndInfo`])는 월드 이벤트(`EventBody`)에 실려 `seq` 와
//!   `state_version` 을 소비한다.
//! - 프레임·스냅샷([`BattleMessage`])은 같은 WebSocket 으로 흐르지만 **`seq`·`state_version` 이 없고**
//!   전투 자체의 `tick` 만 가진다. 재전송 대상이 아니다.
//! - 입력([`BattleActionRequest`])은 `POST /worlds/{world_id}/actions` 본문이며 `battle_id` 가 있으면
//!   전투 입력이다 (`expected_state_version` 대신 `battle_id`).
//!
//! 프레임 크기를 줄이려고 유닛은 ID 로만 가리키고, 정적 정보(진영·최대 HP/MP·맵 크기)는 시작 정보와
//! 스냅샷에만 담는다. 좌표는 소수 둘째 자리로 반올림한 수다.

mod candidate;
mod command;
mod convert;
mod delta;
mod end;
mod frame;
mod id;
mod input;
mod message;
mod recorder;
mod replay;
mod response;
mod start;

pub use candidate::{BattleActionCandidate, CandidateAction};
pub use delta::{BattleDelta, DELTA_POSITION_SCALE, DeltaCooldowns, DeltaUnit, UnitSlots};
pub use end::{
    BattleEndInfo, BattleResult, ContributionInfo, MyReward, PartyEndInfo, TamedInfo,
    UnitRecordInfo,
};
pub use frame::{BattleFrame, Cooldown, FrameEvent, FrameUnit, UnitState};
pub use id::{BattleId, BattleSide};
pub use input::{BattleActionRequest, BattleInput, Point};
pub use message::{BattleMessage, BattleSnapshot};
pub use recorder::Recorder;
pub use replay::{
    BattleRecordList, BattleRecordQuery, BattleRecordSummary, BattleReplay, REPLAY_FORMAT_VERSION,
    REPLAY_KEYFRAME_INTERVAL,
};
pub use response::{BattleActionAccepted, BattleActionResponse};
pub use start::{
    BattleMap, BattlePlace, BattleSetting, BattleStartInfo, BattleUnitInfo, UnitAppearance,
};

#[cfg(test)]
mod tests;
