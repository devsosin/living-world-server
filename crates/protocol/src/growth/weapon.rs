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
