//! 자동 수련 `start_training`·`stop_training` (design/34 C, D-145·D-149): 서버가 허수아비를 쿨다운 간격으로 대신 친다.
//!
//! 탭 연타를 없애 `state_version` 경합(409)을 없앤다. 타격은 예약 작업(`AutoTrainTick`)이 월드 액터 안에서 처리하고,
//! 타격마다 이벤트를 남기지 않고(상태 버전만 오른다) 10타·실제 5초마다와 멈출 때 요약 `training_progress` 를 낸다.
//! 한 캐릭터에 세션은 하나이고 서버가 다시 뜨면 사라진다 (저장하지 않는다).
//! 수련 출처는 `TrainingSource` 와 시드 활동표가 정하므로 출처가 늘어도(단계·지역 제한, G-3) 이 세션 틀을 그대로 쓴다.

use living_world_domain::character::SECONDS_PER_DAY;
use living_world_domain::item::WeaponType;
use living_world_domain::time::GameTime;
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, AutoTrainingKind, AutoTrainingView, ErrorCode,
    EventBody, TrainingStopReason,
};
use living_world_rules::training::{TrainingSource, hidden_open, level_cap, training_def};

use super::change::Rejection;
use super::dummy::{self, STRIKE_STAMINA};
use super::emit::emit;
use super::stage;
use super::{stamina, view};
use crate::clock::ClockReading;
use crate::world::scheduler::JobKind;
use crate::world::types::{AutoTraining, WorldState};

/// 클라이언트 신호가 이만큼(실제 초) 끊기면 세션을 멈춘다.
const DISCONNECT_STOP_SECONDS: u64 = 30;

/// 요약을 내는 타격 수.
const REPORT_EVERY_HITS: u32 = 10;

/// 요약을 내는 실제 초.
const REPORT_EVERY_SECONDS: f64 = 5.0;

/// 이 모듈이 처리하는 행동인가.
pub(super) fn handles(action: ActionId) -> bool {
    matches!(action, ActionId::StartTraining | ActionId::StopTraining)
}

/// `available_actions` 후보: 켜져 있으면 멈추기, 아니면 (훈련장에 있고 활이 아니면) 켜기.
pub(super) fn available(state: &WorldState) -> Option<ActionId> {
    if state.auto_training.is_some() {
        return Some(ActionId::StopTraining);
    }
    let usable = dummy::here(state)
        && state.character.weapon_type(&state.catalog.items) != Some(WeaponType::Bow);
    usable.then_some(ActionId::StartTraining)
}

/// 스냅샷 `character.auto_training`.
pub(super) fn session_view(state: &WorldState) -> Option<AutoTrainingView> {
    state.auto_training.as_ref().map(|auto| AutoTrainingView {
        kind: kind_of(auto.source),
        hits: auto.hits,
        gained: auto.gained.clone(),
    })
}

/// 켜기·끄기를 처리한다. 둘 다 상태에 대해 멱등이다.
pub(super) fn apply(
    state: &mut WorldState,
    now: ClockReading,
    request: &living_world_protocol::ActionRequest,
) -> Result<ActionAccepted, Rejection> {
    if request.action_id == ActionId::StopTraining {
        stop(state, TrainingStopReason::Manual);
    } else {
        start(state, now)?;
    }
    state.last_job += 1;
    Ok(ActionAccepted {
        action_job_id: ActionJobId(format!("job_{}", state.last_job)),
        game_start_seconds: None,
        game_end_seconds: None,
        real_duration_seconds: 0,
        state_version: state.state_version,
        available_actions: view::available_ids(state, now.game_time),
    })
}

fn start(state: &mut WorldState, now: ClockReading) -> Result<(), Rejection> {
    if state.auto_training.is_some() {
        return Ok(());
    }
    if state.battle.is_some() || state.engaging {
        return Err(Rejection::new(
            ErrorCode::InBattle,
            "전투 중에는 훈련할 수 없다",
        ));
    }
    if !dummy::here(state) {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            "훈련장이 있는 정착지에 멈춰 있을 때만 할 수 있다",
        ));
    }
    if state.rest.is_some() {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            "쉬는 동안에는 훈련할 수 없다",
        ));
    }
    let weapon = state.character.weapon_type(&state.catalog.items);
    if weapon == Some(WeaponType::Bow) {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            "활로는 허수아비를 칠 수 없다",
        ));
    }
    let source = source_of(weapon);
    if let Some(reason) = blocked(state, now.game_time, source) {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            start_refusal(reason),
        ));
    }
    let auto = AutoTraining {
        source,
        time_scale: now.time_scale,
        hits: 0,
        gained: Vec::new(),
        reported_hits: 0,
        next_report: report_at(now.game_time, now.time_scale),
    };
    state.jobs.schedule(
        GameTime(now.game_time.0.max(state.character.training.dummy_ready_at)),
        JobKind::AutoTrainTick,
    );
    state.auto_training = Some(auto);
    report(state, None);
    Ok(())
}

/// 예약 작업: 타격 한 번과 다음 예약. 막힌 이유가 생겼으면 세션을 끝낸다. 켜져 있지 않으면 낡은 예약이라 할 일이 없다.
pub(super) fn tick(state: &mut WorldState, due: GameTime, now: GameTime) {
    let Some(auto) = state.auto_training.as_ref() else {
        return;
    };
    let (source, scale) = (
        source_of(state.character.weapon_type(&state.catalog.items)),
        auto.time_scale,
    );
    if let Some(reason) = blocked(state, now, source) {
        stop(state, reason);
        return;
    }
    let ready = state.character.training.dummy_ready_at;
    if now.0 < ready {
        state.jobs.schedule(GameTime(ready), JobKind::AutoTrainTick);
        return;
    }
    let weapon = state.character.weapon_type(&state.catalog.items);
    let gained = dummy::strike(state, now, scale, weapon, false);
    let next_report = report_at(now, scale);
    let interval = dummy::strike_interval(scale);
    // 늦게 처리됐으면(스케줄러 지연) 밀린 만큼 몰아 치지 않고 지금부터 다시 간격을 잰다.
    let next = if now.0 > due.0 + interval {
        now.0 + interval
    } else {
        due.0 + interval
    };
    let Some(auto) = state.auto_training.as_mut() else {
        return;
    };
    auto.source = source;
    auto.hits += 1;
    auto.gained.extend(gained);
    let due_report = auto.hits - auto.reported_hits >= REPORT_EVERY_HITS || now >= auto.next_report;
    if due_report {
        auto.next_report = next_report;
        report(state, None);
    }
    state.jobs.schedule(GameTime(next), JobKind::AutoTrainTick);
}

/// 켜진 세션이 지금 상태로는 계속될 수 없으면 멈춘다 (행동이 이동·휴식·전투를 시작한 직후에 부른다). 멈췄으면 참.
pub(super) fn enforce(state: &mut WorldState, now: GameTime) -> bool {
    let Some(auto) = state.auto_training.as_ref() else {
        return false;
    };
    let source = auto.source;
    let Some(reason) = blocked(state, now, source) else {
        return false;
    };
    // 스태미나·상한은 다음 틱이 판정한다 (행동이 이 둘을 바꾸지 않는다).
    if matches!(
        reason,
        TrainingStopReason::StaminaEmpty
            | TrainingStopReason::StatCapped
            | TrainingStopReason::DayCap
            | TrainingStopReason::WindowClosed
            | TrainingStopReason::HiddenCapped
    ) {
        return false;
    }
    stop(state, reason);
    true
}

/// 세션을 끝내고 멈춘 이유가 든 요약을 낸다. 꺼져 있으면 아무것도 하지 않는다.
pub(super) fn stop(state: &mut WorldState, reason: TrainingStopReason) {
    if state.auto_training.is_some() {
        report(state, Some(reason));
        state.auto_training = None;
    }
}

/// 지금 세션을 계속할 수 없는 이유 (없으면 `None`).
fn blocked(
    state: &WorldState,
    now: GameTime,
    source: TrainingSource,
) -> Option<TrainingStopReason> {
    if state.battle.is_some() || state.engaging {
        return Some(TrainingStopReason::BattleStarted);
    }
    if state.travel.is_some() {
        return Some(TrainingStopReason::Moving);
    }
    if state.rest.is_some() {
        return Some(TrainingStopReason::Resting);
    }
    if !dummy::here(state) {
        return Some(TrainingStopReason::LeftSettlement);
    }
    if state.character.weapon_type(&state.catalog.items) == Some(WeaponType::Bow) {
        return Some(TrainingStopReason::WeaponChanged);
    }
    if state.signal.silent_seconds() >= DISCONNECT_STOP_SECONDS {
        return Some(TrainingStopReason::Disconnected);
    }
    if let Some(visible) = visible_block(state, now, source) {
        // 보이는 수련이 막혀도 숨은 점수가 아직 오를 수 있으면 계속 친다 (design/35 §2).
        if let Some(reason) = hidden_stop(state, now, source, visible) {
            return Some(reason);
        }
    }
    if stamina::current(state, now).current < STRIKE_STAMINA {
        return Some(TrainingStopReason::StaminaEmpty);
    }
    None
}

/// 보이는 수련의 막힘(`visible`)이 있을 때 세션이 멈춰야 하는 이유. 단계 장소에서 근접으로 치고 창이 열려 있고 숨은 점수가 남았으면 `None`.
/// 단계 장소에서 창이 닫혔거나 숨은 점수가 상한이면 그 이유(`window_closed`·`hidden_capped`), 단계 장소가 아니면 `visible` 그대로다.
fn hidden_stop(
    state: &WorldState,
    now: GameTime,
    source: TrainingSource,
    visible: TrainingStopReason,
) -> Option<TrainingStopReason> {
    let stage = stage::location(state)
        .filter(|_| source == TrainingSource::DummyMelee)
        .and_then(|place| {
            state
                .catalog
                .training_stages
                .iter()
                .find(|stage| stage.serves(place))
        });
    let Some(stage) = stage else {
        return Some(visible);
    };
    if !stage.contains_level(state.character.level) {
        return Some(TrainingStopReason::WindowClosed);
    }
    let today = now.0 / SECONDS_PER_DAY;
    (!hidden_open(&state.character, stage, today)).then_some(TrainingStopReason::HiddenCapped)
}

/// 보이는 수련이 막힌 이유 (레벨별 수련 상한, 오늘 이미 +1). 막히지 않았으면 `None`.
fn visible_block(
    state: &WorldState,
    now: GameTime,
    source: TrainingSource,
) -> Option<TrainingStopReason> {
    let def = training_def(&state.catalog.training, source)?;
    if state.character.trained.get(def.stat) >= level_cap(state.character.level) {
        return Some(TrainingStopReason::StatCapped);
    }
    let today = now.0 / SECONDS_PER_DAY;
    (state.character.training.get(def.stat).last_gain_day == Some(today))
        .then_some(TrainingStopReason::DayCap)
}

/// 요약 이벤트를 낸다 (세션 누적 값).
fn report(state: &mut WorldState, stopped: Option<TrainingStopReason>) {
    let Some(auto) = state.auto_training.as_mut() else {
        return;
    };
    auto.reported_hits = auto.hits;
    let body = EventBody::TrainingProgress {
        kind: kind_of(auto.source),
        hits: auto.hits,
        gained: auto.gained.clone(),
        stopped,
    };
    let text = match stopped {
        Some(reason) => format!(
            "자동 수련을 멈췄다: {} (허수아비 {}번)",
            stop_text(reason),
            auto.hits
        ),
        None => format!("자동 수련 중: 허수아비 {}번", auto.hits),
    };
    emit(state, text, body);
}

/// 다음 요약 시각: 실제 5초에 해당하는 게임 시각.
fn report_at(now: GameTime, time_scale: f64) -> GameTime {
    GameTime(
        now.0
            .saturating_add((REPORT_EVERY_SECONDS * time_scale).ceil() as u64),
    )
}

fn source_of(weapon: Option<WeaponType>) -> TrainingSource {
    if weapon == Some(WeaponType::Staff) {
        TrainingSource::StaffDummy
    } else {
        TrainingSource::DummyMelee
    }
}

fn kind_of(source: TrainingSource) -> AutoTrainingKind {
    if source == TrainingSource::StaffDummy {
        AutoTrainingKind::StaffDummy
    } else {
        AutoTrainingKind::DummyMelee
    }
}

fn stop_text(reason: TrainingStopReason) -> &'static str {
    match reason {
        TrainingStopReason::Manual => "그만두었다",
        TrainingStopReason::StaminaEmpty => "스태미나가 바닥났다",
        TrainingStopReason::LeftSettlement => "훈련장을 떠났다",
        TrainingStopReason::Disconnected => "접속이 끊겼다",
        TrainingStopReason::StatCapped => "이 스탯은 지금 레벨의 수련 상한에 닿았다",
        TrainingStopReason::DayCap => "이 스탯은 오늘 이미 올랐다",
        TrainingStopReason::BattleStarted => "전투가 시작됐다",
        TrainingStopReason::Moving => "이동을 시작했다",
        TrainingStopReason::Resting => "쉬기 시작했다",
        TrainingStopReason::WeaponChanged => "허수아비를 칠 수 없는 무기다",
        TrainingStopReason::WindowClosed => "수련 창이 닫혔고 이 스탯의 수련도 더 오르지 않는다",
        TrainingStopReason::HiddenCapped => {
            "숨은 단련이 오늘 또는 단계 상한에 닿았고 이 스탯의 수련도 더 오르지 않는다"
        }
    }
}

fn start_refusal(reason: TrainingStopReason) -> &'static str {
    match reason {
        TrainingStopReason::StaminaEmpty => "스태미나가 모자라다 (쉬어서 회복한다)",
        TrainingStopReason::StatCapped => "이 스탯은 지금 레벨의 수련 상한에 닿았다",
        TrainingStopReason::WindowClosed => "수련 창이 닫혔고 이 스탯의 수련도 더 오르지 않는다",
        TrainingStopReason::HiddenCapped => {
            "숨은 단련이 한도에 닿았고 이 스탯의 수련도 더 오르지 않는다"
        }
        TrainingStopReason::DayCap => "이 스탯은 오늘 이미 올랐다",
        _ => "지금은 자동 수련을 시작할 수 없다",
    }
}
