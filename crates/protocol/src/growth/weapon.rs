//! 무기 계열 숙련 (D-038).

use serde::{Deserialize, Serialize};

use crate::item::WeaponType;

/// 무기 숙련. 스킬과 달리 비밀이 아니라 정확한 진행을 준다.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WeaponProficiency {
    pub weapon_type: WeaponType,
    /// 1~5.
    pub level: u32,
    /// 다음 단계까지의 진행 0~1 (최고 단계는 1).
    pub progress: f64,
}

/// 단련(활동 패시브) 한 줄의 진행 (design/33 "단련"). 무기 숙련 4계열·걷기·맷집이 같은 모양이고,
/// 수련(`training`)과 분리된 값이다. 스킬 숙련과 달리 정확한 값이 보인다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassiveView {
    /// `walking`·`toughness`·`weapon_sword`·`weapon_staff`·`weapon_dagger`·`weapon_bow`.
    pub id: String,
    /// 1~5.
    pub level: u32,
    /// 지금 카운터 값 (걷기는 게임 분, 맷집은 피격 횟수, 무기는 적중 횟수).
    pub progress: u32,
    /// 다음 단계가 되는 카운터 값. 최고 단계면 생략한다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_at: Option<u32>,
}
