//! 캐릭터 타입.

use serde::{Deserialize, Serialize};

use super::dungeon_run::{BossKills, DungeonCooldown, DungeonRun};
use super::exploration::{Exploration, SpecialOffer};
use super::hidden::HiddenProgress;
use super::job::Job;
use super::leadership::Leadership;
use super::learn::LearnCounter;
use super::mastery::{DiscoveryCounters, SkillProgress, WeaponProficiency};
use super::passive::PassiveCounters;
use super::stamina::Stamina;
use super::trail::TrailProgress;
use super::training::Training;
use crate::EntityId;
use crate::attributes::Attributes;
use crate::ids::{LocationId, SkillId};
use crate::item::{Equipment, Inventory};
use crate::npc::NpcAffinity;
use crate::quest::QuestLog;
use crate::stats::BaseStats;
use crate::time::Position;

/// 경험치를 얻은 결과. 스킬은 레벨로 풀리지 않는다(발견형, D-035).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExpGain {
    pub levels_gained: u32,
    /// 이번에 얻은 스탯 포인트.
    pub points_gained: u32,
}

/// 플레이어 캐릭터.
///
/// `level`·`exp`·`stats` 는 서로 맞물려 있으므로 `gain_exp`/`lose_exp` 로만 바꾼다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Character {
    pub id: EntityId,
    pub name: String,
    /// 지금 직업. 전직 직업(상인)이면 능력치 곡선은 `class_base` 를 따른다.
    pub job: Job,
    pub level: u32,
    /// 누적 경험치.
    pub exp: u64,
    pub hp: u32,
    pub mp: u32,
    pub stats: Attributes,
    /// 레벨업 포인트로 배분한 스탯 (되돌릴 수 없다, design/33). 옛 저장본에는 없다.
    #[serde(default, skip_serializing_if = "BaseStats::is_zero")]
    pub allocated: BaseStats,
    /// 수련으로 얻은 스탯 (#364, 서버 내부 카운터가 올린다). 옛 저장본에는 없다.
    #[serde(default, skip_serializing_if = "BaseStats::is_zero")]
    pub trained: BaseStats,
    /// 수련 진행 (활동으로 스탯 +1, design/33 수련, 서버 내부). 옛 저장본에는 없고 0 에서 시작한다.
    #[serde(default, skip_serializing_if = "is_default_training")]
    pub training: Training,
    /// 단계 한정 수련의 숨은 점수 (design/35, 서버 내부). 옛 저장본에는 없고 0 에서 시작한다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<HiddenProgress>,
    /// 통솔 (design/34 H-2, D-162): 전투 결과로 오르내리는 숨은 값, 서버 내부. 옛 저장본에는 없고 0 에서 시작한다.
    #[serde(default, skip_serializing_if = "Leadership::is_default")]
    pub leadership: Leadership,
    /// NPC 호감도 (design/35 §3, 서버 내부, 값은 어디에도 나가지 않는다). 옛 저장본에는 없고 비어 있다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub affinity: Vec<NpcAffinity>,
    /// 아직 배분하지 않은 스탯 포인트 (레벨업마다 +1, 쌓아 둘 수 있다). 옛 저장본에는 없다.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub unspent_points: u32,
    pub gold: u32,
    pub food: u32,
    /// 조련(테이밍) 스킬 수치. 포획 성공률 식의 `조련 스킬` 항이다.
    pub taming: u32,
    pub position: Position,
    pub skills: Vec<SkillId>,
    pub inventory: Inventory,
    /// 발견한 스킬의 숙련 진행 (D-035). 옛 저장본에는 없어 `migrate_skills` 가 `skills` 에서 채운다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skill_progress: Vec<SkillProgress>,
    /// 무기 계열 숙련 (D-038).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub weapon_proficiency: Vec<WeaponProficiency>,
    /// 걷기·맷집 단련 카운터 (design/33 단련, 서버 내부). 옛 저장본에는 없고 0 에서 시작한다.
    #[serde(default, skip_serializing_if = "is_default_passives")]
    pub passives: PassiveCounters,
    /// 발견만 한 스킬의 익힘 조건 카운터 (D-080, 서버 내부, 클라이언트에는 보내지 않는다).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub learn_counters: Vec<LearnCounter>,
    /// 스킬 발견 조건이 읽는 누적 값 (서버 내부).
    #[serde(default, skip_serializing_if = "is_default")]
    pub discovery_counters: DiscoveryCounters,
    /// 흔적 체인 진행 (캐릭터별, design/22). 옛 저장본에는 없다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trail_progress: Vec<TrailProgress>,
    /// 자동 발견 탐색 게이지와 흔적 노출 (design/29 6.6, 서버 내부). 옛 저장본에는 없다.
    #[serde(default, skip_serializing_if = "Exploration::is_empty")]
    pub exploration: Exploration,
    /// 이미 알린 특수 행동 (D-099, 서버 내부). 옛 저장본에는 없다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub special_offers: Vec<SpecialOffer>,
    /// 진행 중이거나 막 끝난 던전 런 (design/22). 옛 저장본에는 없다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dungeon_run: Option<DungeonRun>,
    /// 발견한 숨은 장소 (캐릭터별, D-031). 옛 저장본에는 없다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub discovered_places: Vec<LocationId>,
    /// 클리어한 던전의 재입장 쿨다운.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dungeon_cooldowns: Vec<DungeonCooldown>,
    /// 던전별 보스 처치 횟수 (D-093, 서버 내부). 옛 저장본에는 없다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub boss_kills: Vec<BossKills>,
    /// 착용 장비 4칸. 옛 저장본에는 없어 빈 장비로 읽는다.
    #[serde(default, skip_serializing_if = "Equipment::is_empty")]
    pub equipment: Equipment,
    /// 시작 무기를 이미 골랐는가 (D-029 정정: 직업은 정하지 않는다). 옛 저장본은 `false`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub starting_weapon_chosen: bool,
    /// 전직하기 전에 고른 기본 직업 (상인 같은 전직 직업의 능력치 곡선). 전직 전에는 없다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class_base: Option<Job>,
    /// 스태미나 (달리기, D-005 A). 없으면 생략한다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stamina: Option<Stamina>,
    /// 완료한 NPC 이벤트 ID (서버 내부, 직업 요건이 읽는다). 옛 저장본에는 없다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub completed_events: Vec<String>,
    /// 의뢰 장부 (SRV-178, 서버가 NPC 제안으로 맡긴 일). 옛 저장본에는 없다.
    #[serde(default, skip_serializing_if = "QuestLog::is_empty")]
    pub quests: QuestLog,
}

fn is_default(counters: &DiscoveryCounters) -> bool {
    *counters == DiscoveryCounters::default()
}

fn is_default_passives(counters: &PassiveCounters) -> bool {
    *counters == PassiveCounters::default()
}

fn is_default_training(training: &Training) -> bool {
    *training == Training::default()
}

fn is_zero(value: &u32) -> bool {
    *value == 0
}

fn is_false(value: &bool) -> bool {
    !value
}
