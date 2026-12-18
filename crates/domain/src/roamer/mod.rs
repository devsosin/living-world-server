//! 배회 개체 (D-010): 장소·노선에 묶인 몬스터 무리·여행자·상단·순찰. 위치는 저장하지 않고
//! 월드 시드와 게임 시각의 순수 함수로 계산한다 (`rules::perception`). 저장하는 것은 생존 상태뿐이다.

mod lock;
mod types;

pub use lock::{EncounterLock, EncounterLocks};
pub use types::{Attitude, Roamer, RoamerAnchor, RoamerId, RoamerKind, RoamerSize, Tier, Trend};

#[cfg(test)]
mod tests;
