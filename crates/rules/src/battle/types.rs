//! 전투 입력 타입: 참가자, 보상, 명령 자리.

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::ids::ItemId;
use living_world_domain::map::BattleTerrain;
use living_world_domain::monster::{SPEED_PERCENT_BASE, Variant};
use living_world_domain::unit::{FormationCell, Tactic};

use super::config::BattleConfig;
use super::constants::TIMIDITY_BASE;
use super::loadout::SkillLoadout;
use super::look::UnitLook;
use super::skills::Ability;
use crate::capture::TameProfile;
use crate::variant::TraitEffects;

/// 전투 시작 후 지난 틱 번호 (첫 틱은 1).
pub type Tick = u32;

/// 전투 ID. 승리 보상은 전투 ID 당 한 번만 지급한다.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct BattleId(pub u64);

/// 진영.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Side {
    /// 플레이어 캐릭터와 부대.
    Allied,
    /// 적.
    Hostile,
}

/// 쓰러뜨렸을 때 얻는 보상 (적 참가자 단위, 드롭은 확정 목록).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Bounty {
    pub experience: u32,
    pub gold: u32,
    pub drops: Vec<ItemId>,
    /// 던전 보스 방의 보스인가: 처치 경험치가 일반 풀이 아니라 보스 풀로 정산된다 (D-093).
    pub boss: bool,
    /// 공동 전투에서 조우를 만난 쪽(`drops`)이 아닌 멤버가 따로 굴린 드롭 (개별 굴림, D-189). 단독 전투는 비어 있다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub member_drops: Vec<(EntityId, Vec<ItemId>)>,
}

impl Bounty {
    /// `member` 가 받는 드롭: 따로 굴린 몫이 있으면 그것, 없으면 기본 `drops`.
    pub fn drops_for(&self, member: EntityId) -> &[ItemId] {
        self.member_drops
            .iter()
            .find(|(id, _)| *id == member)
            .map_or(&self.drops, |(_, drops)| drops)
    }
}

/// 전투 참가자. 시작 위치는 서버가 정한다.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BattleParticipant {
    pub id: EntityId,
    pub side: Side,
    pub is_player_character: bool,
    pub stats: Attributes,
    pub hp: u32,
    pub mp: u32,
    pub tactic: Tactic,
    /// 포획 가능 종의 성공률 입력 (`TameProfile::from_species`). `None` 이면 포획 불가 (06 문서).
    /// 적 참가자에만 뜻이 있다.
    pub tame: Option<TameProfile>,
    /// 조련 스킬 수치 (캐릭터의 `taming`). 플레이어 캐릭터에만 뜻이 있다.
    pub taming_skill: u32,
    pub bounty: Bounty,
}

/// 능력치에서 나온 전투 입력 (design/33, D-138). 기본(치명타 0, 공격 속도 100%)이면 옛 동작과 같다.
/// 이동 속도는 `BattleSetup::unit_speeds` 가 싣는다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct UnitCombat {
    /// 치명타 확률 (1/100 %p).
    pub crit_basis_points: u32,
    /// 일반 공격 속도 (기준 100 의 %).
    pub attack_speed_percent: u32,
}

impl Default for UnitCombat {
    fn default() -> UnitCombat {
        UnitCombat {
            crit_basis_points: 0,
            attack_speed_percent: SPEED_PERCENT_BASE,
        }
    }
}

/// 적의 도주 기질 (D-142): 종별 겁과 태도. 서버 전용이고 클라이언트 페이로드에 싣지 않는다.
/// 입력이 없는 적은 겁 50(`TIMIDITY_BASE`)·적대이고, 19 이하 기록은 이 입력을 무시한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Temper {
    /// 종 겁 (0 이면 도주하지 않는다, 기준 50).
    pub timidity: u32,
    /// 플레이어가 먼저 공격한 중립 개체인가 (임계 35%). 적대는 `false` (15%).
    pub provoked: bool,
}

impl Default for Temper {
    fn default() -> Temper {
        Temper {
            timidity: TIMIDITY_BASE,
            provoked: false,
        }
    }
}

/// 전투 시작에 필요한 모든 입력. 같은 `BattleSetup` 과 같은 명령 로그면 같은 결과가 나온다.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BattleSetup {
    pub battle_id: BattleId,
    pub seed: u64,
    pub config: BattleConfig,
    pub participants: Vec<BattleParticipant>,
    /// 플레이어 캐릭터가 쓸 수 있는 스킬(발견·숙련·요건). 없으면 옛 동작 (화염구·방패 방어, 숙련 1).
    /// `loadouts` 에 항목이 없는 플레이어 캐릭터는 이 값을 쓴다 (플레이어가 하나인 전투).
    pub loadout: Option<SkillLoadout>,
    /// 플레이어 캐릭터별 스킬 (공동 전투, D-188). 항목이 있는 캐릭터는 `loadout` 대신 이것을 쓴다. 옛 기록에는 없다.
    #[serde(default)]
    pub loadouts: Vec<(EntityId, SkillLoadout)>,
    /// 아군 유닛의 소유자 (플레이어 캐릭터 ID, 공동 전투). 항목이 없는 아군 유닛은 첫 플레이어 캐릭터의 것이고,
    /// 플레이어 캐릭터는 늘 자기 소유다. 옛 기록에는 없다.
    #[serde(default)]
    pub unit_owners: Vec<(EntityId, EntityId)>,
    /// 유닛별 외형 단서 (참가자 ID 기준, 없으면 비어 있다).
    pub looks: Vec<(EntityId, UnitLook)>,
    /// 유닛별 해금한 고유 스킬 (포획 몬스터 아군, 없으면 비어 있다).
    pub unit_skills: Vec<(EntityId, Vec<Ability>)>,
    /// 유닛별 레벨 (포획 몬스터 아군, 없으면 비어 있다). 규칙에는 영향이 없고 전투 시작 정보에 실린다.
    pub unit_levels: Vec<(EntityId, u32)>,
    /// 유닛별 이동 속도 (기준 100 의 %, D-056). 없는 유닛은 100 이다.
    pub unit_speeds: Vec<(EntityId, u32)>,
    /// 유닛별 개체 변이 (적 몬스터·포획 몬스터 아군, 없으면 비어 있다). 효과는 `unit_traits` 가 따로 싣는다.
    pub unit_variants: Vec<(EntityId, Variant)>,
    /// 유닛별 특성 전투 효과 (`resolve_effects`). 없는 유닛은 효과가 없다.
    pub unit_traits: Vec<(EntityId, TraitEffects)>,
    /// 유닛별 능력치 기반 치명타·공격 속도 (플레이어 캐릭터). 없는 유닛은 기본값이고 옛 기록에는 없다.
    #[serde(default)]
    pub unit_combat: Vec<(EntityId, UnitCombat)>,
    /// 유닛별 도주 기질 (적, 20 부터). 없는 유닛은 기본값이고 옛 기록에는 없다.
    #[serde(default)]
    pub unit_temper: Vec<(EntityId, Temper)>,
    /// 유닛별 일반 공격 사거리 (단위, 24 부터). 없는 유닛은 근접 사거리이고 옛 기록에는 없다.
    #[serde(default)]
    pub unit_ranges: Vec<(EntityId, f64)>,
    /// 유닛별 스킬 사용 순서 (용병·병사, 23 부터, D-159). 앞에 있는 것부터 처음 쓸 수 있는 스킬을 쓴다. 없으면 스킬 없이 일반 공격이고 옛 기록에는 없다.
    #[serde(default)]
    pub unit_skill_orders: Vec<(EntityId, Vec<Ability>)>,
    /// 출전하는 부대 유닛의 평균 사기 (0~100, 22 부터 아군 도주 확률 보정). 없으면 기준값이라 보정이 1 이다.
    #[serde(default)]
    pub army_morale: Option<u32>,
    /// 유닛별 통솔 도주 보정 (용병·사병·포획 몬스터, 27 부터, D-162): 종류별 `1.3 − k × λs`. 없는 유닛은 1이고 옛 기록에는 없다.
    #[serde(default)]
    pub unit_leadership_flee: Vec<(EntityId, f64)>,
    /// 아군 진형 (D-050·D-051): 칸 중심이 시작 위치다. 비어 있으면 옛 자동 배치 (결과가 같다). 아군이 아닌 ID 의 항목은 무시한다.
    pub formation: Vec<FormationCell>,
    /// 전투 배경 지형 (표시용, 규칙에는 영향이 없다). 모르면 `None`.
    pub terrain: Option<BattleTerrain>,
}

impl BattleSetup {
    /// 기본 수치로 만든다.
    pub fn new(
        battle_id: BattleId,
        seed: u64,
        participants: Vec<BattleParticipant>,
    ) -> BattleSetup {
        BattleSetup {
            battle_id,
            seed,
            config: BattleConfig::default(),
            participants,
            loadout: None,
            loadouts: Vec::new(),
            unit_owners: Vec::new(),
            looks: Vec::new(),
            unit_skills: Vec::new(),
            unit_levels: Vec::new(),
            unit_speeds: Vec::new(),
            unit_variants: Vec::new(),
            unit_traits: Vec::new(),
            unit_combat: Vec::new(),
            unit_temper: Vec::new(),
            unit_ranges: Vec::new(),
            unit_skill_orders: Vec::new(),
            army_morale: None,
            unit_leadership_flee: Vec::new(),
            formation: Vec::new(),
            terrain: None,
        }
    }
}
