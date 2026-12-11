//! 틱 결과: 프레임용 사실 정보. 서술 문장은 엔진이 템플릿으로 만든다.

use living_world_domain::EntityId;

use super::geometry::Vec2;
use super::outcome::BattleOutcome;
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
}

/// 유닛 한 명의 틱 끝 상태.
#[derive(Debug, Clone, PartialEq)]
pub struct UnitFrame {
    pub id: EntityId,
    pub side: Side,
    pub position: Vec2,
    pub hp: u32,
    pub mp: u32,
}

/// 한 틱의 결과.
#[derive(Debug, Clone, PartialEq)]
pub struct TickResult {
    pub tick: Tick,
    pub events: Vec<BattleEvent>,
    pub units: Vec<UnitFrame>,
    /// 이 틱에 전투가 끝났으면 결과.
    pub outcome: Option<BattleOutcome>,
}
