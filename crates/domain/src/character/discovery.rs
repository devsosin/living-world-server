//! 스킬 발견 조건: **서버 전용 정적 데이터** (D-035).
//!
//! 이 타입은 일부러 `Serialize`/`Deserialize` 를 구현하지 않는다. 프로토콜·저장본·정적 JSON 으로
//! 나갈 수 없어야 미발견 스킬의 조건이 클라이언트에 새지 않는다.

use crate::ids::SkillId;
use crate::item::WeaponType;

/// 발견 대상 스킬의 조건표(`trade_sense` 는 상인 전직의 요건). `haggling` 은 상인 전직이 부여하므로 없다(D-036).
pub const DISCOVERIES: [SkillDiscovery; 11] = [
    SkillDiscovery {
        skill: "guard",
        condition: DiscoveryCondition::WonBattleBelowHp { percent: 50 },
    },
    SkillDiscovery {
        skill: "power_strike",
        condition: DiscoveryCondition::HitsInBattle {
            weapon: WeaponType::Sword,
            hits: 5,
        },
    },
    SkillDiscovery {
        skill: "fireball",
        condition: DiscoveryCondition::HitsInBattle {
            weapon: WeaponType::Staff,
            hits: 5,
        },
    },
    SkillDiscovery {
        skill: "aimed_shot",
        condition: DiscoveryCondition::HitsInBattle {
            weapon: WeaponType::Bow,
            hits: 5,
        },
    },
    SkillDiscovery {
        skill: "iron_skin",
        condition: DiscoveryCondition::HitsTaken { count: 30 },
    },
    SkillDiscovery {
        skill: "scouting",
        condition: DiscoveryCondition::FirstSignInvestigated,
    },
    SkillDiscovery {
        skill: "tracking",
        condition: DiscoveryCondition::TrailChainCompleted {
            skill: "scouting",
            mastery: 2,
        },
    },
    SkillDiscovery {
        skill: "taming",
        condition: DiscoveryCondition::FirstCaptureAttempt,
    },
    SkillDiscovery {
        skill: "field_medicine",
        condition: DiscoveryCondition::RestEndedBelowHp { percent: 30 },
    },
    SkillDiscovery {
        skill: "leadership",
        condition: DiscoveryCondition::ArmyWins { count: 3 },
    },
    SkillDiscovery {
        skill: "trade_sense",
        condition: DiscoveryCondition::DistinctTrades { count: 10 },
    },
];

/// 발견 조건 술어 (design/21 "발견 조건과 스킬", 수치는 가설).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryCondition {
    /// HP 가 `percent`% 미만이 된 전투를 승리로 끝낸다.
    WonBattleBelowHp { percent: u32 },
    /// 해당 계열 무기로 한 전투에서 적중 `hits` 회.
    HitsInBattle { weapon: WeaponType, hits: u32 },
    /// 누적 피격 `count` 회.
    HitsTaken { count: u32 },
    /// 처음으로 흔적을 조사한다.
    FirstSignInvestigated,
    /// 스킬을 `mastery` 단계 이상 가진 채 흔적 체인을 처음 끝까지 따라가 장소를 발견한다.
    TrailChainCompleted { skill: &'static str, mastery: u32 },
    /// 처음 포획을 시도한다.
    FirstCaptureAttempt,
    /// HP `percent`% 미만에서 휴식을 끝낸다.
    RestEndedBelowHp { percent: u32 },
    /// 부대 유닛과 함께 전투를 `count` 회 승리한다.
    ArmyWins { count: u32 },
    /// 서로 다른 거래를 누적 `count` 회 한다.
    DistinctTrades { count: u32 },
}

/// 스킬 하나의 발견 조건.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillDiscovery {
    pub skill: &'static str,
    pub condition: DiscoveryCondition,
}

impl SkillDiscovery {
    pub fn skill_id(&self) -> SkillId {
        SkillId::new(self.skill)
    }
}
