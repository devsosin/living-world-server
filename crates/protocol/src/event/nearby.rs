//! `nearby_updated`: 주변 목록 갱신 메시지.

use serde::{Deserialize, Serialize};

use crate::snapshot::NearbyView;

/// WebSocket 메시지 `{"kind": "nearby_updated", "payload": {...}}`. 월드 이벤트가 아니다:
/// `seq`·`state_version` 이 없고 재전송·이벤트 조회 대상이 아니다 (전투 프레임과 같은 부류).
/// 접속·재접속 때는 스냅샷 `nearby` 로 복구한다. 모양은 `nearby` 와 같다(전체 목록).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum NearbyMessage {
    NearbyUpdated(NearbyView),
}
