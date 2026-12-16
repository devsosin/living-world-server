//! WebSocket 으로 흐르는 전투 메시지 (월드 이벤트와 구분: `seq`·`state_version` 없음).

use serde::{Deserialize, Serialize};

use super::delta::BattleDelta;
use super::frame::BattleFrame;
use super::start::BattleStartInfo;

/// 재접속 때 프레임보다 먼저 보내는 현재 상태: 정적 정보 + 마지막 프레임.
/// 전투가 아직 한 틱도 진행되지 않았으면 `frame.tick` 은 0 이고 `units` 는 시작 위치다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BattleSnapshot {
    pub start: BattleStartInfo,
    pub frame: BattleFrame,
}

/// `kind` 로 구분한다: `battle_frame`, `battle_snapshot`, `battle_delta`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BattleMessage {
    BattleFrame(BattleFrame),
    BattleSnapshot(BattleSnapshot),
    /// 컴팩트 델타 (SRV-158). 엔진이 기본으로 내보내지 않는다: 클라이언트가 고르는 방식은 클라이언트 작업에서 정한다.
    BattleDelta(BattleDelta),
}
