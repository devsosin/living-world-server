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

/// 단련(활동 패시브) 한 줄 (design/33 "단련"). 무기 숙련 4계열·걷기·맷집이 같은 모양이다.
/// 단계와 서버가 정한 거친 문구만 보이고 카운터·다음 단계 값은 싣지 않는다 (소유자 2026-12-18, J-3 B).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassiveView {
    /// `walking`·`toughness`·`weapon_sword`·`weapon_staff`·`weapon_dagger`·`weapon_bow`.
    pub id: String,
    /// 1~5.
    pub level: u32,
    /// 그 단계의 거친 문구 (서버가 정한 문장).
    pub phrase: String,
}
