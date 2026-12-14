//! 직업 값과 선택 후보.

use living_world_domain::character::Job;
use living_world_domain::ids::ItemId;
use serde::{Deserialize, Serialize};

use crate::item::WeaponType;

/// `character.job`. 기본 직업 3종은 첫 무기가 정하고(D-029) `merchant` 는 전직이다(D-040).
/// `adventurer` 는 첫 무기 선택 전의 기존 저장본이다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CharacterJob {
    Adventurer,
    Warrior,
    Mage,
    Scout,
    Merchant,
}

impl From<Job> for CharacterJob {
    fn from(job: Job) -> CharacterJob {
        match job {
            Job::Adventurer => CharacterJob::Adventurer,
        }
    }
}

/// `choose_first_weapon` 후보: 시작 무기와 그 선택이 정하는 첫 직업.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FirstWeaponOption {
    /// 요청의 `target_id`.
    pub item: ItemId,
    pub weapon_type: WeaponType,
    pub job: CharacterJob,
}

/// `advance_class` 후보: 요건을 채운 직업만 담긴다 (미충족 직업은 보이지 않는다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassOption {
    /// 요청의 `target_id`.
    pub job: CharacterJob,
}
