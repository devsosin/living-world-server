//! 틱 결과: 프레임용 사실 정보. 서술 문장은 엔진이 템플릿으로 만든다.

use living_world_domain::EntityId;

use super::geometry::Vec2;
use super::input::{BattleCommand, CommandError};
use super::outcome::BattleOutcome;
use super::record::UnitRecord;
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
        /// 치명타였는가 (개체 특성 `crit_chance`).
        critical: bool,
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
    /// 회복. `amount` 는 실제로 오른 HP (최대 HP 로 잘린 값), `target_hp` 는 회복 뒤 HP.
    /// 지금 이 이벤트를 내는 규칙은 없다 (회복 스킬·효과가 생기면 쓴다, 계약만 먼저 고정).
    Healed {
        unit: EntityId,
        target: EntityId,
        amount: u32,
        target_hp: u32,
    },
    /// 비플레이어 유닛이 가장자리 구역에 닿아 전투를 떠났다. HP 는 그대로다.
    Withdrew { unit: EntityId },
    /// 테이밍 시도와 판정 결과. 성공하면 대상은 전투에서 빠지고 `BattleState::tamed()` 에 남는다.
    TameAttempted {
        unit: EntityId,
        target: EntityId,
        success: bool,
    },
}

/// 유닛 한 명의 틱 끝 상태.
#[derive(Debug, Clone, PartialEq)]
pub struct UnitFrame {
    pub id: EntityId,
    pub side: Side,
    pub position: Vec2,
    pub hp: u32,
    pub mp: u32,
    /// 이탈해 전투를 떠났는지 (떠난 뒤에도 프레임에는 남는다).
    pub withdrawn: bool,
    /// 도주 중인지 (이탈하면 `false`, `withdrawn` 이 대신 켜진다).
    pub fleeing: bool,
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
    /// 전투가 끝난 틱에만 채운다: 유닛별 기록 (전투 시작 시 목록 순서).
    pub records: Vec<UnitRecord>,
    /// 이 틱에 전투가 끝났으면 결과.
    pub outcome: Option<BattleOutcome>,
}
