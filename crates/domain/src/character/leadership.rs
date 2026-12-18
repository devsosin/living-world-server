//! 통솔 (design/34 H-2, D-162): 군대와 함께 치른 전투 결과로 오르내리는 숨은 값. 서버만 저장하고 스냅샷·AI 에는 값을 싣지 않는다
//! (거친 단계 `tier` 만 나간다). 갱신 식은 `rules::leadership` 에 있고 여기는 저장 모양만 가진다.

use serde::{Deserialize, Serialize};

/// 기억하는 최근 전투 키 수 (같은 적 구성 반복 판정).
pub const RECENT_BATTLE_KEYS: usize = 30;

/// 캐릭터의 통솔 상태. 옛 저장본에는 없고 0 에서 시작한다.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Leadership {
    /// 통솔 값 (0~100, 소수).
    pub value: f64,
    /// 지금 거친 단계 (0~4). 경계에서 2 이상 넘어야 바뀐다 (히스테리시스).
    pub tier: u8,
    /// 최근 전투의 적 구성 키 (오래된 것이 앞, 최대 `RECENT_BATTLE_KEYS`).
    pub recent: Vec<u64>,
    /// `day_up`·`day_down` 이 센 게임 날짜.
    pub day: u64,
    /// 그날 올린 합 (0 이상).
    pub day_up: f64,
    /// 그날 내린 합 (0 이상, 크기).
    pub day_down: f64,
    /// 마지막으로 센 전투 번호 (같은 전투를 다시 반영해도 한 번만 센다).
    pub last_battle: u64,
}

impl Leadership {
    /// 처음 상태(0)와 같은가 (저장에서 생략).
    pub fn is_default(&self) -> bool {
        *self == Leadership::default()
    }
}
