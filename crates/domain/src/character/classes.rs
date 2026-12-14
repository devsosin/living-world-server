//! 직업 선택·전직 요건표 (design/21, D-029·D-040). **서버 정적 데이터**: 요건을 채우기 전에는
//! 후보가 보이지 않으므로(스킬 숨김 원칙과 같다) 이 표는 프로토콜로 나가지 않는다.

use super::job::Job;
use crate::item::WeaponType;

/// 숙련 3단계 = 적중 30회 (design/21, 가설).
const PROFICIENT: u32 = 3;

/// 직업 요건표: 전사·마법사·정찰자·사수(기본)와 상인(전직, PHASE 2 유일).
pub const CLASSES: [ClassDef; 5] = [
    ClassDef {
        job: Job::Warrior,
        kind: ClassKind::Basic,
        requires: &[
            ClassRequirement::WeaponLevel {
                weapon: WeaponType::Sword,
                level: PROFICIENT,
            },
            ClassRequirement::Skill("power_strike"),
        ],
    },
    ClassDef {
        job: Job::Mage,
        kind: ClassKind::Basic,
        requires: &[
            ClassRequirement::WeaponLevel {
                weapon: WeaponType::Staff,
                level: PROFICIENT,
            },
            ClassRequirement::Skill("fireball"),
        ],
    },
    ClassDef {
        job: Job::Scout,
        kind: ClassKind::Basic,
        requires: &[
            ClassRequirement::WeaponLevel {
                weapon: WeaponType::Dagger,
                level: PROFICIENT,
            },
            ClassRequirement::Skill("scouting"),
        ],
    },
    ClassDef {
        job: Job::Ranger,
        kind: ClassKind::Basic,
        requires: &[
            ClassRequirement::WeaponLevel {
                weapon: WeaponType::Bow,
                level: PROFICIENT,
            },
            ClassRequirement::Skill("aimed_shot"),
        ],
    },
    ClassDef {
        job: Job::Merchant,
        kind: ClassKind::Advanced,
        requires: &[ClassRequirement::Skill("trade_sense")],
    },
];

/// 직업 선택 요건 한 줄.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassRequirement {
    /// 그 계열 무기 숙련 `level` 단계 이상.
    WeaponLevel { weapon: WeaponType, level: u32 },
    /// 그 스킬을 발견했다.
    Skill(&'static str),
}

/// 직업 하나의 요건.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClassDef {
    pub job: Job,
    /// `None` 이면 기본 직업(모험가에서 `choose_class`), 있으면 그 직업을 이미 골랐을 때 `advance_class` 로 가는 전직.
    /// 상인은 어떤 기본 직업에서든 전직할 수 있어 `Merchant` 자신만 `Any` 부모다.
    pub kind: ClassKind,
    pub requires: &'static [ClassRequirement],
}

/// 직업 종류.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassKind {
    /// 모험가에서 한 번 고르는 기본 직업.
    Basic,
    /// 기본 직업을 고른 뒤 어떤 기본 직업에서든 갈 수 있는 전직.
    Advanced,
}

/// 이 직업을 얻을 때 부여되는 스킬 (상인의 `haggling`, D-036).
pub fn granted_skill(job: Job) -> Option<&'static str> {
    (job == Job::Merchant).then_some("haggling")
}

/// 직업 정의.
pub fn class_def(job: Job) -> Option<&'static ClassDef> {
    CLASSES.iter().find(|def| def.job == job)
}
