//! 전투 경계: 시작과 끝만 월드 상태를 건드린다 (이벤트 `seq`·`state_version` 소비, 전투원의 개인 시간 정지·재개).
//! 전투 중의 틱·프레임은 월드 상태를 바꾸지 않는다 (`crate::battle`). 월드 시계는 멈추지 않는다 (D-188):
//! 전투 중인 캐릭터의 예약만 멈췄다가 끝나면 멈춘 만큼 뒤로 밀리고, 다른 캐릭터는 그대로 흐른다.

use std::sync::Arc;

use living_world_domain::time::GameTime;
use living_world_protocol::TrainingStopReason;
use living_world_protocol::{
    BattleEndInfo, BattlePlace, BattleResult, BattleSide, BattleStartInfo, ErrorCode, EventBody,
    MyReward, RestEndReason,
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

/// 시작이 확정된 전투의 멤버들.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Begun {
    /// 전투를 치르는 캐릭터들 (요청 순서).
    pub members: Vec<u64>,
    /// 그중 지금 접속하지 않은 캐릭터: 처음부터 자동 조종으로 돈다 (D-017).
    pub absent: Vec<u64>,
}

/// 전투 시작을 확정한다: 멤버마다 `battle_started` 이벤트, 개인 시간 정지. 멤버가 이미 전투 중이면 거절한다.
/// `members` 가 비어 있으면 활성 캐릭터 하나다. 멈추기 전에 이미 만기된 예약 작업을 먼저 처리해, 멈춘 시각에 밀린 일이 없게 한다.
pub async fn begin_battle(
    store: &WorldStore,
    clock: Arc<dyn Clock>,
    start: BattleStartInfo,
    members: Vec<u64>,
) -> Result<Begun, WorldError> {
    store
        .run(move |state| {
            let now = clock.now().game_time;
            settle_due(state, now);
            let members = if members.is_empty() {
                vec![state.roster.active()]
            } else {
                members
            };
            let busy = members.iter().any(|&id| {
                !state.roster.contains(id)
                    || state.personal_of(id).is_none_or(|own| own.battle.is_some())
            });
            if busy {
                return Err(WorldError::rejected(
                    ErrorCode::InvalidAction,
                    "이미 전투 중이다",
                    state.state_version,
                ));
            }
            let absent = members
                .iter()
                .copied()
                .filter(|&id| !state.roster.is_connected(id))
                .collect();
            for &id in &members {
                state.with_character(id, |state| enter(state, now, &start));
            }
            Ok(Begun { members, absent })
        })
        .await?
}

/// 멤버 한 명의 전투 시작: 쉬던 중이면 끊고(회복한 만큼 확정), 전투 상태로 들어가 `battle_started` 를 낸다.
fn enter(state: &mut WorldState, now: GameTime, start: &BattleStartInfo) {
    rest::interrupt(state, now, RestEndReason::Battle);
    let notables: Vec<String> = start
        .units
        .iter()
        .filter(|unit| unit.side == BattleSide::Hostile)
        .filter_map(|unit| unit.variant.as_ref()?.title.clone())
        .collect();
    let mut start = start.clone();
    state.battle = Some(start.battle_id);
    auto_train::stop(state, TrainingStopReason::BattleStarted);
    state.engaging = false;
    start.place = place::battle_place(state);
    emit(
        state,
        text::battle_started(&notables, start.place.as_ref()),
        EventBody::BattleStarted(start),
    );
    let me = state.roster.active();
    state.jobs.hold(me, now);
}

/// 전투 시작 요청이 실패했을 때 조우에서 전투로 가던 멤버들의 대기와 개체 잠금을 푼다.
pub async fn abort_engaging(store: &WorldStore, members: Vec<u64>) -> Result<(), WorldError> {
    store
        .run(move |state| {
            // 시작하지 못한 전투가 잡은 개체 잠금은 조우를 만난 쪽(첫 멤버)의 마지막 전투 번호가 가리킨다.
            encounter_lock::release(state, state.last_battle);
            for id in members {
                state.with_character(id, |state| state.engaging = false);
            }
        })
        .await
}

/// 전투 종료를 확정한다: 멤버마다 `battle_ended` 이벤트, 호출자가 준 결과 반영(`apply`: 보상·위치 복귀·편입),
/// 개인 시간 재개 (멈춘 만큼 예약이 뒤로 밀린다). 한 액터 작업이라 중간 상태가 보이지 않는다.
/// `ends` 는 멤버별 종료 정보다 (첫 멤버가 조우를 만난 쪽이고, 그의 조우·접촉이 모든 멤버의 서술과 정산에 쓰인다).
/// 이벤트 순서는 `battle_ended` 가 먼저, 결과 반영으로 생긴 이벤트(편입 등)가 그 뒤다.
pub async fn finish_joint_battle<F>(
    store: &WorldStore,
    clock: Arc<dyn Clock>,
    ends: Vec<(u64, BattleEndInfo)>,
    mut apply: F,
) -> Result<(), WorldError>
where
    F: FnMut(&mut WorldState, u64) + Send + 'static,
{
    store
        .run(move |state| {
            let now = clock.now().game_time;
            // 조우를 만난 쪽(첫 멤버)만 조우를 들고 있다: 다른 멤버의 서술·정산에 같은 상대를 쓰게 먼저 복사해 둔다.
            let encounter = ends
                .first()
                .and_then(|(id, _)| state.with_character(*id, |state| state.encounter.clone()))
                .flatten();
            for (id, end) in ends {
                state.with_character(id, |state| {
                    if state.encounter.is_none() {
                        state.encounter = encounter.clone();
                    }
                    conclude(state, now, end, |state| apply(state, id));
                    state.jobs.release(id, now);
                });
            }
        })
        .await?;
    store.wake();
    Ok(())
}

/// 공동 전투의 경험치를 나눌 인원 (D-055 배수의 n): 멤버마다 본인 하나와 출전한 포획 몬스터를 센 합이다.
/// 참가 조건을 못 채운 멤버도 센다: 그 몫은 남에게 가지 않고 사라진다 (D-189).
pub async fn party_sharers(
    store: &WorldStore,
    ends: Vec<(u64, BattleEndInfo)>,
) -> Result<u32, WorldError> {
    store
        .run(move |state| {
            ends.iter()
                .map(|(member, end)| {
                    state
                        .with_character(*member, |state| {
                            1 + outcome::reward::tamed_sharers(state, end)
                        })
                        .unwrap_or(1)
                })
                .sum::<u64>() as u32
        })
        .await
}

/// 활성 캐릭터 한 명의 전투 종료를 확정한다 (단독 전투).
pub async fn finish_battle<F>(
    store: &WorldStore,
    clock: Arc<dyn Clock>,
    end: BattleEndInfo,
    apply: F,
) -> Result<(), WorldError>
where
    F: FnOnce(&mut WorldState) + Send + 'static,
{
    let me = store.run(|state| state.roster.active()).await?;
    let mut apply = Some(apply);
    finish_joint_battle(store, clock, vec![(me, end)], move |state, _| {
        if let Some(apply) = apply.take() {
            apply(state);
        }
    })
    .await
}

/// 공동 전투의 결과에 이 캐릭터가 받은 몫(`my_reward`)을 적는다: 승리했고 참가 조건을 채웠을 때만 있다.
fn claim_summary(state: &WorldState, end: &mut BattleEndInfo, experience: u64) {
    let BattleResult::Victory { gold, drops, .. } = &end.result else {
        return;
    };
    let Some(party) = &mut end.party else {
        return;
    };
    let me = state.character.id.0;
    let took_part = party
        .contributions
        .iter()
        .any(|line| line.character == me && line.participated);
    party.my_reward = took_part.then(|| MyReward {
        experience,
        gold: *gold,
        drops: drops.clone(),
    });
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
    state.encounter_cooldown_until = Some(cooldown_until(now));
    let foe = state
        .encounter
        .as_ref()
        .map_or(UNKNOWN_FOE, |encounter| encounter.name.as_str());
    let in_dungeon = dungeon::foes(state).is_some();
    state.activity_time = now;
    let share = outcome::player_share(state, &end);
    claim_summary(
        state,
        &mut end,
        share.as_ref().map_or(0, |share| share.player),
    );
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
pub async fn current_battle_place(
    store: &WorldStore,
    character: u64,
) -> Result<Option<BattlePlace>, WorldError> {
    store
        .run(move |state| {
            state
                .with_character(character, |state| place::battle_place(state))
                .flatten()
        })
        .await
}
