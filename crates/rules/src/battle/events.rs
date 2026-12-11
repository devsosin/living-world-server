//! 틱 결과: 프레임용 사실 정보. 서술 문장은 엔진이 템플릿으로 만든다.

use living_world_domain::EntityId;

use super::geometry::Vec2;
use super::input::{BattleCommand, CommandError};
use super::outcome::BattleOutcome;
use super::skills::{Ability, AbilityCooldown};
use super::types::{Side, Tick};

/// 한 틱에 일어난 일.
#[derive(Debug, Clone, PartialEq)]
pub enum BattleEvent {
    /// 일반 공격 한 번. 빗나가면 `damage` 는 0.
    Attacked {
        attacker: EntityId,
        target: EntityId,
        hit: bool,
        damage: u32,
        target_hp: u32,
    },
    /// 유닛이 쓰러졌다.
    Defeated { unit: EntityId },
    /// 스킬 사용. 피해가 없는 스킬은 `damage` 0.
    SkillUsed {
        unit: EntityId,
        skill: Ability,
        target: Option<EntityId>,
        damage: u32,
    },
    /// 테이밍 시도가 받아들여졌다 (조건·비용 처리 끝). 성공 판정은 server#8 이 잇는다.
    TameRequested { unit: EntityId, target: EntityId },
}

/// 유닛 한 명의 틱 끝 상태.
#[derive(Debug, Clone, PartialEq)]
pub struct UnitFrame {
    pub id: EntityId,
    pub side: Side,
    pub position: Vec2,
    pub hp: u32,
    pub mp: u32,
    /// 재사용 대기 중인 능력만.
    pub cooldowns: Vec<AbilityCooldown>,
}

/// 한 틱의 결과.
#[derive(Debug, Clone, PartialEq)]
pub struct TickResult {
    pub tick: Tick,
    pub events: Vec<BattleEvent>,
    pub units: Vec<UnitFrame>,
    /// 이 틱에 적용하려다 상태가 바뀌어 거부된 명령 (로그에는 남기지 않는다).
    pub rejected: Vec<(BattleCommand, CommandError)>,
    /// 이 틱에 전투가 끝났으면 결과.
    pub outcome: Option<BattleOutcome>,
}
