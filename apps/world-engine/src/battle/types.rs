//! 전투 런타임이 밖과 주고받는 타입.

use std::fmt::{self, Debug, Formatter};

use living_world_protocol::BattleEndInfo;
use living_world_rules::battle::{BattleSetup, BattleState};

use crate::world::WorldState;

/// 전투가 끝날 때 `battle_ended` 이벤트와 같은 액터 작업 안에서 불리는 훅.
/// 보상·위치 복귀·부대 편입은 여기서 월드 상태에 반영한다 (server#13).
pub type EndHook = Box<dyn FnOnce(&mut WorldState, &BattleReport) + Send>;

/// 끝난 전투의 기록: 확정된 종료 정보와 최종 전투 상태 (시드·규칙 버전·명령 로그·포획 개체는 상태에서 읽는다).
#[derive(Debug, Clone)]
pub struct BattleReport {
    pub end: BattleEndInfo,
    pub state: BattleState,
}

/// 전투 시작 요청: 참가자·시드가 담긴 설정과 종료 훅.
pub struct StartBattle {
    pub setup: BattleSetup,
    pub on_end: Option<EndHook>,
}

impl StartBattle {
    /// 종료 훅 없이 시작한다 (헤드리스 전투).
    pub fn new(setup: BattleSetup) -> StartBattle {
        StartBattle {
            setup,
            on_end: None,
        }
    }

    /// 종료 훅을 붙인다.
    pub fn on_end(mut self, hook: EndHook) -> StartBattle {
        self.on_end = Some(hook);
        self
    }
}

impl Debug for StartBattle {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.debug_struct("StartBattle")
            .field("battle_id", &self.setup.battle_id)
            .field("on_end", &self.on_end.is_some())
            .finish()
    }
}
