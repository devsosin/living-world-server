//! 숙련 진행: 스킬(발견형, D-035)과 무기 계열(D-038). 단계는 누적 횟수에서 파생한다.

use serde::{Deserialize, Serialize};

use crate::ids::SkillId;
use crate::item::WeaponType;

/// 숙련 최고 단계.
pub const MAX_MASTERY: u32 = 5;

/// 단계가 오르는 누적 횟수 (2·3·4·5 단계). 스킬·무기 숙련 공통이며 플레이어에게 숫자로 보이지 않는다.
pub const MASTERY_THRESHOLDS: [u32; 4] = [10, 30, 70, 150];

/// 발견한 스킬의 진행. 발견 즉시 단계 1(횟수 0)이다. 미발견 스킬은 목록에 없다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillProgress {
    pub skill: SkillId,
    /// 내부 누적 횟수(비공개).
    pub counter: u32,
}

impl SkillProgress {
    /// 숙련 단계 1~5.
    pub fn mastery(&self) -> u32 {
        level_for_counter(self.counter)
    }
}

/// 누적 횟수가 가리키는 단계 (1~5).
pub fn level_for_counter(counter: u32) -> u32 {
    1 + MASTERY_THRESHOLDS
        .iter()
        .filter(|&&threshold| counter >= threshold)
        .count() as u32
}

/// 무기 계열 숙련. 계열을 처음 쥘 때 생긴다(1단계).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeaponProficiency {
    pub weapon_type: WeaponType,
    pub counter: u32,
}

impl WeaponProficiency {
    pub fn level(&self) -> u32 {
        level_for_counter(self.counter)
    }
}

/// 발견 조건이 읽는 누적 값 (서버 내부).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiscoveryCounters {
    /// 누적 피격 횟수 (`iron_skin`).
    pub hits_taken: u32,
    /// 부대와 함께 거둔 승리 (`leadership`).
    pub army_wins: u32,
    /// 서로 다른 거래 횟수 (`trade_sense`).
    pub distinct_trades: u32,
}
