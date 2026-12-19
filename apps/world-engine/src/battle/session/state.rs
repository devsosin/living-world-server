//! 세션 상태: 전투 상태, 적용 틱이 붙은 입력 로그, 멱등 키. 태스크 하나만 만진다 (잠금 없음).
//! 플레이어 캐릭터가 여럿(공동 전투)이어도 한 세션이 한 틱에 모두를 돌린다: 입력은 낸 캐릭터에게만 가고, 프레임의 행동 후보는 캐릭터마다 다르다.

use std::collections::HashMap;

use living_world_domain::EntityId;
use living_world_protocol::Recorder;
use living_world_protocol::{
    BattleActionAccepted, BattleActionRequest, BattleEndInfo, BattleFrame, BattleInput,
    BattleMessage, BattleReplay, BattleSnapshot, ErrorCode, IdempotencyKey,
};
use living_world_rules::actions::battle_options_for;
use living_world_rules::battle::{
    BattleCommand, BattleError, BattleState, LoggedCommand, Tick, UnitFrame, step_logged,
    validate_command,
};

use crate::battle::constants::MAX_INPUTS;

/// 한 틱을 진행한 결과: 낼 프레임과, 이 틱에 끝났다면 종료 정보.
pub(super) struct Advance {
    /// 행동 후보를 싣지 않은 틱 프레임. 캐릭터에게는 `Session::frame_for` 로 후보를 얹어 보낸다.
    pub frame: BattleFrame,
    pub end: Option<BattleEndInfo>,
}

pub(super) struct Session {
    state: BattleState,
    /// 플레이어 캐릭터들 (유닛 순서). 하나뿐이면 옛 단일 플레이어 전투와 같은 로그 모양을 쓴다.
    players: Vec<EntityId>,
    /// 플레이어마다 직접 조종한(자동 조종이 아닌) 틱 수 (`players` 와 같은 순서): 보상 참가 조건의 입력이다.
    connected: Vec<u32>,
    /// 적용 틱이 붙은 명령 로그: 재현의 근거. 검증을 통과한 입력만 든다.
    log: Vec<LoggedCommand>,
    /// 멱등 키는 낸 캐릭터마다 따로 센다 (다른 사람의 키와 겹쳐도 충돌이 아니다).
    keys: HashMap<(EntityId, IdempotencyKey), (BattleInput, Tick)>,
    previous: Option<Vec<UnitFrame>>,
    /// 다시 보기용 델타 기록기 (SRV-151).
    recorder: Recorder,
}

impl Session {
    /// 플레이어 캐릭터가 없는 전투는 직접 입력을 받지 않는다 (모든 입력이 거절된다).
    pub fn new(state: BattleState) -> Session {
        let recorder = Recorder::new(&BattleSnapshot::from(&state));
        let players: Vec<EntityId> = state
            .units
            .iter()
            .filter(|u| u.is_player_character)
            .map(|u| u.id)
            .collect();
        let connected = vec![0; players.len()];
        Session {
            state,
            players,
            connected,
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
    pub fn into_parts(self) -> (BattleState, BattleReplay, Vec<(EntityId, u32)>) {
        let connected = self.players.into_iter().zip(self.connected).collect();
        (self.state, self.recorder.finish(), connected)
    }

    /// `actor` 캐릭터의 입력을 검증해 다음 틱에 적용하도록 쌓는다. 같은 캐릭터의 같은 키·같은 입력은 첫 응답을 그대로 돌려준다.
    pub fn submit(
        &mut self,
        actor: u64,
        request: &BattleActionRequest,
    ) -> Result<BattleActionAccepted, ErrorCode> {
        let accepted = |applied_tick| BattleActionAccepted {
            battle_id: request.battle_id,
            applied_tick,
        };
        let actor = self.player_for(actor);
        let key = (actor, request.idempotency_key.clone());
        if let Some((input, applied_tick)) = self.keys.get(&key) {
            return if *input == request.input {
                Ok(accepted(*applied_tick))
            } else {
                Err(ErrorCode::IdempotencyKeyConflict)
            };
        }
        request.input.validate_shape()?;
        let command = request.input.to_rules_command()?;
        validate_command(&self.state, actor, &command).map_err(ErrorCode::from)?;
        if self.keys.len() >= MAX_INPUTS * self.players.len().max(1) {
            return Err(ErrorCode::InvalidAction);
        }
        let applied_tick = self.state.tick + 1;
        self.push(actor, applied_tick, command);
        self.keys.insert(key, (request.input.clone(), applied_tick));
        Ok(accepted(applied_tick))
    }

    /// 접속 여부가 바뀌었다: 끊기면 그 캐릭터만 다음 틱부터 자동 조종, 다시 접속하면 직접 조종으로 돌아간다 (D-017).
    pub fn set_present(&mut self, character: u64, present: bool) {
        let player = self.player_for(character);
        let applied_tick = self.state.tick + 1;
        self.push(
            player,
            applied_tick,
            BattleCommand::Autopilot { on: !present },
        );
    }

    /// 캐릭터가 조종하는 플레이어 유닛: 플레이어가 하나뿐이면 그 유닛이다 (유닛 ID 를 캐릭터와 따로 정한 단독 전투), 여럿이면 캐릭터 ID 와 같은 유닛이다.
    fn player_for(&self, character: u64) -> EntityId {
        match self.players.as_slice() {
            [only] => *only,
            _ => EntityId(character),
        }
    }

    /// 로그에 쌓는다. 플레이어가 하나뿐이면 낸 사람을 적지 않아 옛 기록과 같은 모양이다.
    fn push(&mut self, actor: EntityId, tick: Tick, command: BattleCommand) {
        let logged = if self.players.len() > 1 {
            LoggedCommand::by(actor, tick, command)
        } else {
            LoggedCommand::solo(tick, command)
        };
        self.log.push(logged);
    }

    /// 틱 하나를 진행한다 (쌓인 입력은 그 틱에 적용된다).
    pub fn advance(&mut self) -> Result<Advance, BattleError> {
        let result = step_logged(&mut self.state, &self.log)?;
        self.count_connected();
        let battle_id = self.state.battle_id;
        let frame = BattleFrame::from_tick(battle_id, &result, self.previous.as_deref());
        self.recorder.push(&frame);
        let end = BattleEndInfo::from_tick(battle_id, &result, self.state.tamed());
        self.previous = Some(result.units);
        Ok(Advance { frame, end })
    }

    /// 이번 틱에 직접 조종 중인 플레이어의 접속 틱을 센다.
    fn count_connected(&mut self) {
        for (player, ticks) in self.players.iter().zip(&mut self.connected) {
            let direct = self
                .state
                .units
                .iter()
                .find(|unit| unit.id == *player)
                .is_some_and(|unit| !unit.autopilot);
            *ticks += u32::from(direct);
        }
    }

    /// `viewer` 캐릭터가 받을 프레임: 틱 프레임에 그 캐릭터의 행동 후보를 얹는다.
    pub fn frame_for(&self, frame: &BattleFrame, viewer: u64) -> BattleFrame {
        let viewer = self.player_for(viewer);
        frame
            .clone()
            .with_available_actions(&battle_options_for(&self.state, viewer))
    }

    /// 재접속용 메시지: 정적 정보와 지금 프레임 (그 캐릭터의 행동 후보 포함).
    pub fn snapshot(&self, viewer: u64) -> BattleMessage {
        let viewer = self.player_for(viewer);
        let mut snapshot = BattleSnapshot::from(&self.state);
        snapshot.frame = snapshot
            .frame
            .with_available_actions(&battle_options_for(&self.state, viewer));
        BattleMessage::BattleSnapshot(snapshot)
    }
}
