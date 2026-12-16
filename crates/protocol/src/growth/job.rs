//! 직업 값과 선택 후보.

use living_world_domain::character::Job;
use living_world_domain::ids::ItemId;
use serde::{Deserialize, Serialize};

use crate::item::WeaponType;

/// `character.job`. 시작은 `adventurer` 이고 무기는 직업을 정하지 않는다(D-029 정정). 무기 숙련·스킬 요건을 채우면
/// `choose_class` 로 기본 직업(`warrior`·`mage`·`scout`·`ranger`) 하나를 고르고, 그 뒤 `advance_class` 로 `merchant` 같은 전직을 한다(D-040).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CharacterJob {
    Adventurer,
    Warrior,
    Mage,
    Scout,
    Ranger,
    Merchant,
    /// 이벤트 직업: 경비 대장의 이벤트를 마친 뒤 `advance_class` 로 전직한다.
    Sentinel,
}

impl From<Job> for CharacterJob {
    fn from(job: Job) -> CharacterJob {
        match job {
            Job::Adventurer => CharacterJob::Adventurer,
            Job::Warrior => CharacterJob::Warrior,
            Job::Mage => CharacterJob::Mage,
            Job::Scout => CharacterJob::Scout,
            Job::Ranger => CharacterJob::Ranger,
            Job::Merchant => CharacterJob::Merchant,
            Job::Sentinel => CharacterJob::Sentinel,
        }
    }
}

/// `choose_starting_weapon` 후보: 시작 무기와 그 계열. 직업은 정하지 않으므로 직업 안내를 싣지 않는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartingWeaponOption {
    /// 요청의 `target_id`.
    pub item: ItemId,
    pub weapon_type: WeaponType,
}

/// `choose_class`(직업 미선택) 또는 `advance_class`(선택 뒤) 의 후보: 요건을 채운 직업만 담긴다 (미충족 직업은 보이지 않는다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassOption {
    /// 요청의 `target_id`.
    pub job: CharacterJob,
}

impl From<CharacterJob> for Job {
    fn from(job: CharacterJob) -> Job {
        match job {
            CharacterJob::Adventurer => Job::Adventurer,
            CharacterJob::Warrior => Job::Warrior,
            CharacterJob::Mage => Job::Mage,
            CharacterJob::Scout => Job::Scout,
            CharacterJob::Ranger => Job::Ranger,
            CharacterJob::Merchant => Job::Merchant,
            CharacterJob::Sentinel => Job::Sentinel,
        }
    }
}
