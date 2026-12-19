//! 공동 전투 (D-188): 한 전투에 캐릭터 여럿, 같은 틱, 각자 자기 캐릭터만 조종한다.

use std::sync::{Arc, Mutex};

use living_world_protocol::{
    BattleActionRequest, BattleId, BattleInput, BattleMessage, BattleResult, ErrorCode, EventBody,
    IdempotencyKey,
};
use living_world_rules::battle::BattleCommand;

use super::fixture::{Captured, JOINT_CHARACTERS, Rig, joint_rig, joint_setup};
use crate::battle::usecase::submit;
use crate::battle::{BattleReport, StartBattle};
use crate::world::{Caller, DEV_WORLD_ID, Player, Seat, WorldError};

const BATTLE: BattleId = BattleId(21);

type Paid = Arc<Mutex<Vec<(u64, BattleReport)>>>;

fn members() -> Vec<u64> {
    JOINT_CHARACTERS[..2].to_vec()
}

async fn start_joint(rig: &Rig) -> Captured {
    let captured = Captured::default();
    let slot = Captured::clone(&captured);
    let request = StartBattle::new(joint_setup(21, &members(), 900))
        .members(members())
        .on_end(Box::new(move |_, report| {
            // 훅은 멤버마다 불린다: 마지막 것만 남기지 않게 첫 호출을 지킨다.
            slot.lock().unwrap().get_or_insert_with(|| report.clone());
        }));
    rig.app.start_battle(DEV_WORLD_ID, request).await.unwrap();
    captured
}

fn guard(key: &str) -> BattleActionRequest {
    BattleActionRequest {
        battle_id: BATTLE,
        idempotency_key: IdempotencyKey(key.into()),
        input: BattleInput::UseSkill {
            skill_id: "guard".into(),
            target_id: None,
        },
    }
}

async fn send_as(rig: &Rig, character: u64) -> Result<(), ErrorCode> {
    let store = rig.app.world(DEV_WORLD_ID).unwrap();
    let player = Player {
        caller: Caller::Legacy,
        character: Some(character),
    };
    submit(
        DEV_WORLD_ID,
        Seat::new(store, &player),
        rig.app.battles(),
        guard("k1"),
    )
    .await
    .map(|_| ())
    .map_err(|error| match error {
        WorldError::Rejected(api) => api.code,
        other => panic!("거절이 아니다: {other:?}"),
    })
}

#[tokio::test(start_paused = true)]
async fn every_member_gets_the_same_tick_with_their_own_actions() {
    let mut rig = joint_rig();
    start_joint(&rig).await;
    rig.ticks(3).await;
    let mut seen: Vec<(Option<u64>, u32, bool)> = Vec::new();
    while let Ok(cast) = rig.frames.try_recv() {
        if let BattleMessage::BattleFrame(frame) = cast.message {
            seen.push((cast.to, frame.tick, !frame.available_actions.is_empty()));
        }
    }
    for member in members() {
        let mine: Vec<_> = seen.iter().filter(|(to, ..)| *to == Some(member)).collect();
        assert!(mine.len() >= 3, "{member} 가 틱마다 프레임을 받는다");
        assert!(mine.iter().all(|(_, _, actions)| *actions));
    }
    let ticks = |member: u64| -> Vec<u32> {
        seen.iter()
            .filter(|(to, ..)| *to == Some(member))
            .map(|(_, tick, _)| *tick)
            .collect()
    };
    assert_eq!(ticks(JOINT_CHARACTERS[0]), ticks(JOINT_CHARACTERS[1]));
}

#[tokio::test(start_paused = true)]
async fn only_members_can_send_input_and_each_owns_their_own_unit() {
    let rig = joint_rig();
    start_joint(&rig).await;
    rig.ticks(2).await;
    assert_eq!(send_as(&rig, JOINT_CHARACTERS[0]).await, Ok(()));
    assert_eq!(send_as(&rig, JOINT_CHARACTERS[1]).await, Ok(()));
    // 전투 밖의 캐릭터에게는 없는 전투다.
    assert_eq!(
        send_as(&rig, JOINT_CHARACTERS[2]).await,
        Err(ErrorCode::BattleNotFound)
    );
}

#[tokio::test(start_paused = true)]
async fn a_disconnected_member_goes_on_autopilot_alone() {
    let rig = joint_rig();
    let captured = start_joint(&rig).await;
    rig.ticks(5).await;
    rig.app
        .battles()
        .disconnected(DEV_WORLD_ID, JOINT_CHARACTERS[1])
        .await;
    rig.ticks(190).await;
    let report = captured.lock().unwrap().clone().expect("전투가 끝났다");
    let toggles: Vec<_> = report
        .state
        .command_log()
        .iter()
        .map(|logged| (logged.actor.map(|actor| actor.0), logged.command))
        .collect();
    assert_eq!(
        toggles,
        vec![(
            Some(JOINT_CHARACTERS[1]),
            BattleCommand::Autopilot { on: true }
        )]
    );
}

#[tokio::test(start_paused = true)]
async fn the_end_reaches_every_member_and_their_time_resumes() {
    let rig = joint_rig();
    start_joint(&rig).await;
    rig.ticks(5).await;
    let fighting = rig
        .world(|state| {
            members()
                .into_iter()
                .map(|id| state.with_character(id, |s| s.battle).flatten())
                .collect::<Vec<_>>()
        })
        .await;
    assert_eq!(fighting, vec![Some(BATTLE), Some(BATTLE)]);
    rig.ticks(190).await;
    let ended = rig
        .world(|state| {
            members()
                .into_iter()
                .map(|id| {
                    state
                        .with_character(id, |s| {
                            let ended = s
                                .events
                                .since(living_world_protocol::EventSeq(0))
                                .iter()
                                .any(|event| matches!(event.body, EventBody::BattleEnded(_)));
                            (s.battle.is_none(), ended)
                        })
                        .unwrap()
                })
                .collect::<Vec<_>>()
        })
        .await;
    assert_eq!(ended, vec![(true, true), (true, true)]);
    assert!(rig.app.battles().is_idle(DEV_WORLD_ID));
}

#[tokio::test(start_paused = true)]
async fn another_battle_runs_in_the_same_world_at_the_same_time() {
    let rig = joint_rig();
    start_joint(&rig).await;
    let request = StartBattle::new(joint_setup(22, &JOINT_CHARACTERS[2..], 901))
        .members(JOINT_CHARACTERS[2..].to_vec());
    rig.app.start_battle(DEV_WORLD_ID, request).await.unwrap();
    rig.ticks(2).await;
    assert!(!rig.app.battles().is_idle(DEV_WORLD_ID));
    // 멤버가 이미 전투 중이면 두 번째 전투에 들어갈 수 없다.
    let again = StartBattle::new(joint_setup(23, &JOINT_CHARACTERS[..1], 902))
        .members(JOINT_CHARACTERS[..1].to_vec());
    assert!(rig.app.start_battle(DEV_WORLD_ID, again).await.is_err());
    rig.ticks(190).await;
    assert!(rig.app.battles().is_idle(DEV_WORLD_ID));
}

/// 쉽게 이기는 공동 전투: 약한 적이 경험치·골드 현상금을 건다.
fn winnable() -> StartBattle {
    let mut setup = joint_setup(21, &members(), 900);
    let foe = setup.participants.last_mut().unwrap();
    foe.stats.max_hp = 20;
    foe.hp = 20;
    foe.bounty.experience = 100;
    foe.bounty.gold = 40;
    StartBattle::new(setup).members(members())
}

/// 멤버마다 불리는 종료 훅이 받은 보고서를 (캐릭터, 보고서)로 모은다.
fn collecting(request: StartBattle) -> (StartBattle, Paid) {
    let paid = Paid::default();
    let slot = Paid::clone(&paid);
    let request = request.on_end(Box::new(move |state, report| {
        slot.lock()
            .unwrap()
            .push((state.character.id.0, report.clone()));
    }));
    (request, paid)
}

#[tokio::test(start_paused = true)]
async fn a_member_who_never_took_part_gets_nothing_and_their_share_vanishes() {
    let rig = joint_rig();
    let (request, paid) = collecting(winnable());
    // 둘째는 처음부터 끊겨 있다: 접속 틱이 0 이라 참가 조건을 못 채운다.
    rig.app.start_battle(DEV_WORLD_ID, request).await.unwrap();
    rig.app
        .battles()
        .disconnected(DEV_WORLD_ID, JOINT_CHARACTERS[1])
        .await;
    rig.ticks(190).await;
    let paid = paid.lock().unwrap().clone();
    let reward_of = |character: u64| {
        let (_, report) = paid.iter().find(|(id, _)| *id == character).unwrap();
        match &report.end.result {
            BattleResult::Victory {
                experience, gold, ..
            } => (*experience, *gold),
            other => panic!("승리가 아니다: {other:?}"),
        }
    };
    assert_eq!(reward_of(JOINT_CHARACTERS[0]), (100, 40));
    assert_eq!(reward_of(JOINT_CHARACTERS[1]), (0, 0));
    let party = paid[0].1.end.party.clone().expect("공동 전투 요약");
    assert_eq!(party.sharers, 2, "참가 못 한 멤버도 인원에 센다");
    let flags: Vec<bool> = party.contributions.iter().map(|c| c.participated).collect();
    assert_eq!(flags, vec![true, false]);
}
