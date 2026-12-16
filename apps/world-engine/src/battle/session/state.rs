//! 세션 상태: 전투 상태, 적용 틱이 붙은 입력 로그, 멱등 키. 태스크 하나만 만진다 (잠금 없음).

use std::collections::HashMap;

use living_world_domain::EntityId;
use living_world_protocol::{
    BattleActionAccepted, BattleActionRequest, BattleEndInfo, BattleFrame, BattleInput,
    BattleMessage, BattleReplay, BattleSnapshot, ErrorCode, IdempotencyKey,
};
use living_world_rules::actions::battle_options;
use living_world_rules::battle::{
    BattleCommand, BattleError, BattleState, Tick, UnitFrame, step, validate_command,
};

use crate::battle::constants::MAX_INPUTS;
use crate::battle::record::Recorder;

/// 한 틱을 진행한 결과: 낼 프레임과, 이 틱에 끝났다면 종료 정보.
pub(super) struct Advance {
    pub frame: BattleFrame,
    pub end: Option<BattleEndInfo>,
}

pub(super) struct Session {
    state: BattleState,
    player: EntityId,
    /// `(적용 틱, 명령)` 로그: 재현의 근거. 검증을 통과한 입력만 든다.
    log: Vec<(Tick, BattleCommand)>,
    keys: HashMap<IdempotencyKey, (BattleInput, Tick)>,
    previous: Option<Vec<UnitFrame>>,
    /// 다시 보기용 델타 기록기 (SRV-151).
    recorder: Recorder,
}

impl Session {
    /// 플레이어 캐릭터가 없는 전투는 직접 입력을 받지 않는다 (`player` 가 비면 모든 입력이 거절된다).
    pub fn new(state: BattleState) -> Session {
        let recorder = Recorder::new(&BattleSnapshot::from(&state));
        let player = state
            .units
            .iter()
            .find(|u| u.is_player_character)
            .map_or(EntityId(0), |u| u.id);
        Session {
            state,
            player,
            log: Vec::new(),
            keys: HashMap::new(),
            previous: None,
            recorder,
        }
    }

    pub fn state(&self) -> &BattleState {
        &self.state
    }

    /// 끝난 전투의 상태와 쌓은 재생 기록.
    pub fn into_parts(self) -> (BattleState, BattleReplay) {
        (self.state, self.recorder.finish())
    }

    /// 입력을 검증해 다음 틱에 적용하도록 쌓는다. 같은 키의 같은 입력은 첫 응답을 그대로 돌려준다.
    pub fn submit(
        &mut self,
        request: &BattleActionRequest,
    ) -> Result<BattleActionAccepted, ErrorCode> {
        let accepted = |applied_tick| BattleActionAccepted {
            battle_id: request.battle_id,
            applied_tick,
        };
        if let Some((input, applied_tick)) = self.keys.get(&request.idempotency_key) {
            return if *input == request.input {
                Ok(accepted(*applied_tick))
            } else {
                Err(ErrorCode::IdempotencyKeyConflict)
            };
        }
        request.input.validate_shape()?;
        let command = request.input.to_rules_command()?;
        validate_command(&self.state, self.player, &command).map_err(ErrorCode::from)?;
        if self.keys.len() >= MAX_INPUTS {
            return Err(ErrorCode::InvalidAction);
        }
        let applied_tick = self.state.tick + 1;
        self.log.push((applied_tick, command));
        self.keys.insert(
            request.idempotency_key.clone(),
            (request.input.clone(), applied_tick),
        );
        Ok(accepted(applied_tick))
    }

    /// 접속 여부가 바뀌었다: 모두 끊기면 다음 틱부터 자동 조종, 다시 접속하면 직접 조종으로 돌아간다 (D-017).
    pub fn set_present(&mut self, present: bool) {
        let applied_tick = self.state.tick + 1;
        self.log
            .push((applied_tick, BattleCommand::Autopilot { on: !present }));
    }

    /// 틱 하나를 진행한다 (쌓인 입력은 그 틱에 적용된다).
    pub fn advance(&mut self) -> Result<Advance, BattleError> {
        let result = step(&mut self.state, &self.log)?;
        let battle_id = self.state.battle_id;
        let base = BattleFrame::from_tick(battle_id, &result, self.previous.as_deref());
        self.recorder.push(&base);
        let frame = base.with_available_actions(&battle_options(&self.state));
        let end = BattleEndInfo::from_tick(battle_id, &result, self.state.tamed());
        self.previous = Some(result.units);
        Ok(Advance { frame, end })
    }

    /// 재접속용 메시지: 정적 정보와 지금 프레임 (행동 후보 포함).
    pub fn snapshot(&self) -> BattleMessage {
        let mut snapshot = BattleSnapshot::from(&self.state);
        snapshot.frame = snapshot
            .frame
            .with_available_actions(&battle_options(&self.state));
        BattleMessage::BattleSnapshot(snapshot)
    }
}
