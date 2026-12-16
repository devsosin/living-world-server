//! 전투 프레임: 매 틱 보내는 작은 메시지. `seq`·`state_version` 을 쓰지 않는다.

use living_world_domain::EntityId;
use serde::{Deserialize, Serialize};

use super::candidate::BattleActionCandidate;
use super::id::BattleId;

/// 유닛의 이번 틱 행동 상태.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitState {
    Idle,
    Moving,
    Attacking,
    /// 스킬 사용 중 (서버 입력 처리 server#16 이후 쓰인다).
    Casting,
    /// 쓰러짐 (HP 0). 이후 프레임에도 남는다.
    Defeated,
    /// 도주 중 (D-016): 가장자리로 평소의 0.7배 속도로 이동하며 공격하지 않는다. 쫓거나 원거리 스킬로 마무리할 수 있고,
    /// 이탈해도 준 피해 비율만큼 경험치·골드를 준다. 이탈하면 `withdrawn` 으로 바뀐다.
    Fleeing,
    /// 가장자리로 이탈해 전투를 떠남 (HP 유지). 이후 프레임에도 남고 행동·표적이 되지 않는다.
    Withdrawn,
}

impl UnitState {
    /// 컴팩트 델타(`battle_delta`)에 싣는 숫자: idle 0, moving 1, attacking 2, casting 3, defeated 4, fleeing 5, withdrawn 6.
    pub fn code(self) -> u8 {
        match self {
            UnitState::Idle => 0,
            UnitState::Moving => 1,
            UnitState::Attacking => 2,
            UnitState::Casting => 3,
            UnitState::Defeated => 4,
            UnitState::Fleeing => 5,
            UnitState::Withdrawn => 6,
        }
    }
}

/// 남은 재사용 대기(틱). `skill` 은 스킬 ID 문자열.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cooldown {
    pub skill: String,
    pub ticks: u32,
}

/// 유닛 한 명의 틱 끝 상태. 정적 정보는 시작 정보에 있다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FrameUnit {
    pub id: EntityId,
    /// `[x, y]`, 소수 둘째 자리.
    pub pos: [f64; 2],
    pub hp: u32,
    pub mp: u32,
    /// 재사용 대기 중인 스킬만. 없으면 생략한다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cd: Vec<Cooldown>,
    pub state: UnitState,
}

/// 이번 틱에 일어난 일. `type` 으로 구분한다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FrameEvent {
    /// 일반 공격. 빗나가면 `damage` 는 0.
    Attacked {
        attacker: EntityId,
        target: EntityId,
        hit: bool,
        damage: u32,
        /// 치명타였는가 (개체 특성). 아니면 생략한다.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        critical: bool,
        target_hp: u32,
    },
    Defeated {
        unit: EntityId,
    },
    /// 비플레이어 유닛이 가장자리 구역에 닿아 전투를 떠났다.
    Withdrew {
        unit: EntityId,
    },
    SkillUsed {
        unit: EntityId,
        skill: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<EntityId>,
        /// 이 스킬이 준 피해 (떠오르는 숫자용). 피해가 없는 스킬이면 생략한다.
        #[serde(default, skip_serializing_if = "is_zero")]
        damage: u32,
    },
    /// 포획 몬스터의 고유 스킬이 자동 발동했다 (D-044 B). 플레이어 지시가 아니다.
    UnitSkillUsed {
        unit: EntityId,
        skill: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<EntityId>,
        tick: u32,
        /// 이 스킬이 준 피해. 피해가 없으면 생략한다.
        #[serde(default, skip_serializing_if = "is_zero")]
        damage: u32,
    },
    /// 회복. `amount` 는 실제로 오른 HP, `target_hp` 는 회복 뒤 HP (떠오르는 숫자용).
    Healed {
        unit: EntityId,
        target: EntityId,
        amount: u32,
        target_hp: u32,
    },
    /// 테이밍 시도 결과.
    TameAttempted {
        unit: EntityId,
        target: EntityId,
        success: bool,
    },
}

/// `{"kind": "battle_frame", ...}` 의 본문 (`kind` 는 [`BattleMessage`](super::BattleMessage) 가 붙인다).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BattleFrame {
    pub battle_id: BattleId,
    pub tick: u32,
    pub units: Vec<FrameUnit>,
    /// 이벤트가 없으면 생략한다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<FrameEvent>,
    /// 플레이어 캐릭터의 전투 중 스킬·포획 후보. 서버가 매 틱 계산하고 클라이언트는 따르기만 한다.
    /// 전투가 끝났거나 플레이어가 쓰러졌으면 비어 생략한다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub available_actions: Vec<BattleActionCandidate>,
}

/// serde `skip_serializing_if` 용.
fn is_zero(value: &u32) -> bool {
    *value == 0
}
