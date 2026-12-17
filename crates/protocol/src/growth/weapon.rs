//! 무기 계열 숙련 (D-038).

use serde::{Deserialize, Serialize};

use living_world_domain::stats::StatId;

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

/// 수련(활동으로 스탯 +1, design/33) 한 스탯의 진행. 항상 4개(힘·체력·민첩·지능)다.
/// 단련(`passives`)과 분리된 값이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrainingView {
    pub stat: StatId,
    /// 다음 +1 까지 채운 양. `next_at` 과 같은 (임의) 단위라 **비율(`progress ÷ next_at`)로만** 쓴다.
    pub progress: u64,
    /// 다음 +1 에 필요한 양 (이미 얻은 수가 늘수록 커진다: 체감).
    pub next_at: u64,
    /// 수련으로 얻은 포인트.
    pub gained: u32,
    /// 지금 레벨의 수련 상한 `min(8, 1 + 레벨 ÷ 10)`.
    pub cap: u32,
    /// 오늘(게임 날짜) 더 얻을 수 있는 포인트: 0 또는 1. 상한에 닿았거나 오늘 이미 얻었으면 0.
    pub daily_left: u32,
}
