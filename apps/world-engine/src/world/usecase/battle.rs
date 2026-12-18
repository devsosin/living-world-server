//! 전투 경계: 시작과 끝만 월드 상태를 건드린다 (이벤트 `seq`·`state_version` 소비, 시계 정지·재개).
//! 전투 중의 틱·프레임은 월드 상태를 바꾸지 않는다 (`crate::battle`).

use std::sync::Arc;

use living_world_domain::time::GameTime;
use living_world_protocol::TrainingStopReason;
use living_world_protocol::{
    BattleEndInfo, BattlePlace, BattleResult, BattleSide, BattleStartInfo, ErrorCode, EventBody,
    RestEndReason,
};
use living_world_rules::movement::cooldown_until;

use super::contact;
use super::dungeon;
use super::emit::emit;
use super::encounter_lock;
use super::place;
use super::settle::settle_due;
use super::text;
use super::{auto_train, narration, nearby, outcome, recovery, rest, resume};
use crate::clock::Clock;
use crate::world::errors::WorldError;
use crate::world::faction;
use crate::world::repository::WorldStore;
use crate::world::types::WorldState;

/// 조우 상대 이름을 알 수 없을 때(조우 없이 시작한 헤드리스 전투) 문장에 쓰는 이름.
const UNKNOWN_FOE: &str = "상대";

/// 전투 시작을 확정한다: `battle_started` 이벤트, 월드 시계 정지. 이미 전투 중이면 거절한다.
/// 시계를 멈추기 전에 이미 만기된 예약 작업을 먼저 처리해, 멈춘 시각에 밀린 일이 없게 한다.
pub async fn begin_battle(
    store: &WorldStore,
    clock: Arc<dyn Clock>,
    mut start: BattleStartInfo,
) -> Result<(), WorldError> {
    let owner = store
        .run_battle(move |state| {
            settle_due(state, clock.now().game_time);
            if state.battle.is_some() {
                return Err(WorldError::rejected(
                    ErrorCode::InvalidAction,
                    "이미 전투 중이다",
                    state.state_version,
                ));
            }
            // 쉬던 중이면 끊고 회복한 만큼 확정한다 (조우가 없던 헤드리스 전투 대비).
            rest::interrupt(state, clock.now().game_time, RestEndReason::Battle);
            let notables: Vec<String> = start
                .units
                .iter()
                .filter(|unit| unit.side == BattleSide::Hostile)
                .filter_map(|unit| unit.variant.as_ref()?.title.clone())
                .collect();
            state.battle = Some(start.battle_id);
            auto_train::stop(state, TrainingStopReason::BattleStarted);
            state.engaging = false;
            start.place = place::battle_place(state);
            emit(
                state,
                text::battle_started(&notables, start.place.as_ref()),
                EventBody::BattleStarted(start),
            );
            clock.pause();
            Ok(state.roster.active())
        })
        .await??;
    store.set_battle_owner(Some(owner));
    Ok(())
}

/// 전투 시작 요청이 실패했을 때 조우에서 전투로 가던 잠금을 푼다.
pub async fn abort_engaging(store: &WorldStore) -> Result<(), WorldError> {
    store
<<<<<<< HEAD
        .run_battle(|state| {
            state.engaging = false;
            state.roster.end_battle();
        })
        .await?;
    store.set_battle_owner(None);
    Ok(())
=======
        .run(|state| {
            state.engaging = false;
            // 시작하지 못한 전투가 잡은 개체 잠금도 푼다.
            encounter_lock::release(state, state.last_battle);
        })
        .await
>>>>>>> origin/develop
}

/// 전투 종료를 확정한다: `battle_ended` 이벤트, 호출자가 준 결과 반영(`apply`: 보상·위치 복귀·편입),
/// 월드 시계 재개 (멈춘 게임 시각에서). 한 액터 작업이라 중간 상태가 보이지 않는다.
/// 이벤트 순서는 `battle_ended` 가 먼저, 결과 반영으로 생긴 이벤트(편입 등)가 그 뒤다.
pub async fn finish_battle<F>(
    store: &WorldStore,
    clock: Arc<dyn Clock>,
    end: BattleEndInfo,
    apply: F,
) -> Result<(), WorldError>
where
    F: FnOnce(&mut WorldState) + Send + 'static,
{
    store
        .run_battle(move |state| {
            conclude(state, clock.now().game_time, end, apply);
            clock.resume();
        })
        .await?;
    store.set_battle_owner(None);
    store.wake();
    Ok(())
}

/// 전투 종료의 월드 쪽 확정 (시계는 건드리지 않는다): 전투 해제, 쿨다운, `battle_ended` 이벤트,
/// 결과 반영, 접촉 정리, 주변 갱신. 접속 중 종료와 재시작 때 끊긴 전투 종결이 같은 길을 쓴다.
pub(super) fn conclude<F>(state: &mut WorldState, now: GameTime, mut end: BattleEndInfo, apply: F)
where
    F: FnOnce(&mut WorldState),
{
    end.place = place::battle_place(state);
    let victory = matches!(end.result, BattleResult::Victory { .. });
    let result = end.result.clone();
    if let Some(battle) = state.battle.take() {
        encounter_lock::release(state, battle.0);
    }
    state.battle_seed = None;
    state.roster.end_battle();
    state.encounter_cooldown_until = Some(cooldown_until(now));
    let foe = state
        .encounter
        .as_ref()
        .map_or(UNKNOWN_FOE, |encounter| encounter.name.as_str());
    let in_dungeon = dungeon::foes(state).is_some();
    state.activity_time = now;
    let share = outcome::player_share(state, &end);
    let text = narration::battle_ended(&end, foe, share.as_ref());
    emit(state, text, EventBody::BattleEnded(end));
    apply(state);
    // 던전 전투 방이었다면 결과가 런을 잇는다 (승리는 방 해결·클리어, 패배는 런 실패).
    dungeon::after_battle(state, now, &result, share.map(|share| share.player));
    // 전투가 바꾼 HP 가 새 기준이다: 멈춘 시계의 지금부터 회복을 센다.
    recovery::touch(state, now);
    // 끊긴 이동이 있으면 이어 가거나 멈춘다 (HP 는 전투 결과가 반영된 값이다).
    resume::after(state, now, &result);
    // 승리했으면 그 자리의 사건에 토벌 기여를 남긴다.
    if victory && !in_dungeon {
        faction::hunt(state, now);
    }
    contact::settle_battle(state, victory, now);
    // 접촉 종료: 주변을 즉시 1회 갱신한다 (멈춘 게임 시각 기준).
    nearby::request(state, true);
    nearby::flush(state, now);
}

/// 전투가 끝나기 직전의 위치 (다시 보기 기록에 붙인다: `battle_ended.place` 와 같은 값).
pub async fn current_battle_place(store: &WorldStore) -> Result<Option<BattlePlace>, WorldError> {
    store.run_battle(|state| place::battle_place(state)).await
}
