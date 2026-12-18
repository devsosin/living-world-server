//! 부대 스냅샷: 도메인 `Army` 에 PHASE 2 값이 붙는다.

use living_world_domain::attributes::AttributeEntry;
use living_world_domain::character::{MAX_LEVEL, exp_for_level};
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::unit::{Army, Unit, UnitKind, UnitStatEntry};
use living_world_rules::army::battle_ready;
use serde::{Deserialize, Serialize};

use super::job::UnitJobView;
use super::upkeep::UpkeepPreview;

pub use living_world_domain::unit::DEFAULT_MORALE;

/// 유닛 + 스냅샷 전용 값. `Unit` 필드(사기 `morale`·용병 `wage` 포함)는 그대로 평평하게 놓인다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UnitView {
    #[serde(flatten)]
    pub unit: Unit,
    /// 포획 몬스터의 종 ID. 포획 몬스터가 아니면 성장 필드 전체가 없다 (design/26).
    /// `level`·`xp`·`bond`·`skills` 는 `Unit`(평평하게 놓임)이 싣는다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub species: Option<MonsterSpeciesId>,
    /// 지금 전투에 나갈 수 있는가: 준비 상태(부상 아님)·HP 1 이상·사기 20 이상 (design/24). 서버가 전투 로스터를
    /// 짜는 규칙(`rules::army::battle_ready`)과 같은 값이다. 클라이언트는 상태·사기로 추측하지 않는다.
    #[serde(default)]
    pub battle_ready: bool,
    /// 지금 `feed_unit` 을 보낼 수 있는가 (포획 몬스터만: 식량 1 이상·준비 상태·오늘 급식 전). 스냅샷이 채운다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub can_feed: Option<bool>,
    /// 다음 레벨까지 남은 경험치. 최고 레벨이면 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xp_to_next: Option<u64>,
    /// 플레이어 레벨 기준의 레벨 상한. `level` 이 이 값에 닿으면 경험치가 쌓이지 않는다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level_cap: Option<u32>,
    /// 스탯 시트가 있는 유닛의 스탯 4종 합계·구성·상한 (힘/체력/민첩/지능 순). 희귀도(`rarity`)와 원본 값(`base_stats`·
    /// `growth_milli`·`allocated`)은 `Unit` 의 평평한 필드로 함께 나간다. `Unit.stats`(능력치)와 이름이 겹치지 않게 `stat_entries` 다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stat_entries: Vec<UnitStatEntry>,
    /// 스탯 시트가 있는 유닛의 미배분 포인트 (`얻은 수 - 배분한 수` 로 계산한 값). 시트가 없으면 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unspent_points: Option<u32>,
    /// 직업이 있는 용병·사병의 직업·단계·다음 승급 (스냅샷이 채운다). 평평한 `job_id` 는 같은 행의 ID 다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job: Option<Box<UnitJobView>>,
    /// 직업이 있는 용병·병사가 전투에서 쓰는 스킬 순서 (켜 둔 것만, 정하지 않았으면 라인 기본 순서, D-159 A). 스냅샷이 채운다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_order: Option<Vec<String>>,
    /// 순서에 넣을 수 있는 스킬 ID (그 라인의 카탈로그 스킬). 직업이 없으면 생략.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skill_options: Vec<String>,
    /// 순서에 넣을 수 있는 칸 수 (직업 단계 1~3). 직업이 없으면 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_slots: Option<u32>,
    /// 스탯 시트가 있는 유닛의 치명타·이동·공격 속도 (플레이어 `attributes[]` 와 같은 모양·식, 스냅샷이 채운다). 시트가 없으면 생략.
    /// 공격 속도의 숙련 항목은 없다 (유닛은 숙련 기록이 없다).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attributes: Vec<AttributeEntry>,
}

impl From<&Unit> for UnitView {
    fn from(unit: &Unit) -> UnitView {
        let species = match &unit.kind {
            UnitKind::CapturedMonster { species } => Some(species.clone()),
            UnitKind::Mercenary | UnitKind::Soldier => None,
        };
        let level = unit.growth.level_or_default();
        let leveled = species.is_some() || unit.sheet.is_active();
        let xp_to_next = (leveled && level < MAX_LEVEL)
            .then(|| exp_for_level(level + 1).saturating_sub(unit.growth.xp_or_default()));
        UnitView {
            unit: unit.clone(),
            species,
            battle_ready: battle_ready(unit),
            can_feed: None,
            xp_to_next,
            level_cap: None,
            stat_entries: unit.sheet.entries(level).map(Vec::from).unwrap_or_default(),
            unspent_points: unit
                .sheet
                .is_active()
                .then(|| unit.sheet.unspent_points(level)),
            job: None,
            skill_order: None,
            skill_options: Vec::new(),
            skill_slots: None,
            attributes: Vec::new(),
        }
    }
}

/// 스냅샷 `army`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArmyView {
    pub units: Vec<UnitView>,
    /// 지휘 상한(슬롯 수). 생략하면 기존 규칙의 상한.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slots_cap: Option<u32>,
    /// 다음 정산 예상.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub upkeep_preview: Option<UpkeepPreview>,
    /// 통솔의 거친 5단계 0~4 (design/34 H-2, D-162). 값은 어디에도 싣지 않는다. 옛 서버는 생략한다 (= 0).
    #[serde(default)]
    pub leadership_tier: u8,
}

impl From<&Army> for ArmyView {
    fn from(army: &Army) -> ArmyView {
        ArmyView {
            units: army.units().iter().map(UnitView::from).collect(),
            slots_cap: u32::try_from(army.capacity()).ok(),
            upkeep_preview: None,
            leadership_tier: 0,
        }
    }
}
