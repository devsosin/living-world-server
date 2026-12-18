//! 스케줄러 태스크: tokio 가상 시간(`start_paused`)과 수동 시계로, 실제 대기 없이 돈다.

use std::sync::Arc;
use std::time::Duration;

use living_world_domain::time::{GameTime, Position};
use living_world_protocol::{ActionId, ActionRequest, IdempotencyKey, StateVersion};
use living_world_storage::MemoryReviews;
use tokio::time::sleep;

use super::*;
use crate::clock::{ManualTime, ScaledClock};
use crate::world::repository::builtin_state;
use crate::world::usecase;

#[test]
fn wait_is_game_seconds_over_scale() {
    let now = ClockReading {
        game_time: GameTime(100),
        time_scale: 6.0,
        server_time_ms: 0,
    };
    assert_eq!(real_wait(GameTime(1900), now), Duration::from_secs(300));
    let stuck = ClockReading {
        time_scale: 0.0,
        ..now
    };
    assert_eq!(real_wait(GameTime(1900), stuck), IDLE_RECHECK);
}

#[tokio::test(start_paused = true)]
async fn scheduler_submits_arrival_without_any_request() {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(63_189_600), 6.0));
    let store = WorldStore::spawn(builtin_state().unwrap());
    store
        .run(|state| state.map.routes[0].danger = 0)
        .await
        .unwrap();
    spawn(store.clone(), clock.clone());
    let request = ActionRequest {
        action_id: ActionId::MoveToLocation,
        target_id: None,
        replace_target_id: None,
        target: None,
        mode: None,
        kind: None,
        amount: None,
        continue_after_battle: None,
        ready: None,
        slot: None,
        count: None,
        choice: None,
        filter: None,
        formation: None,
        skills: None,
        choice_id: None,
        expected_state_version: StateVersion(1),
        idempotency_key: IdempotencyKey("k".into()),
    };
    let request = ActionRequest {
        target_id: Some("north_forest".into()),
        ..request
    };
    usecase::act(&store, clock, request).await.unwrap();
    time.advance_seconds(1500);
    // 가상 시간이 스케줄러의 만기(1500 초)를 지나가게 한다.
    sleep(Duration::from_secs(1501)).await;
    let position = store
        .run(|state| state.character.position.clone())
        .await
        .unwrap();
    assert!(matches!(position, Position::AtNode { .. }));
    let version = store.run(|state| state.state_version).await.unwrap();
    assert_eq!(version, StateVersion(3));
}

#[tokio::test(start_paused = true)]
async fn scheduler_stops_the_move_at_a_checkpoint_without_any_request() {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(63_189_600), 6.0));
    let store = WorldStore::spawn(builtin_state().unwrap());
    store
        .run(|state| state.map.routes[0].danger = 10)
        .await
        .unwrap();
    spawn(store.clone(), clock.clone());
    let request = ActionRequest {
        action_id: ActionId::MoveToLocation,
        target_id: Some("north_forest".into()),
        replace_target_id: None,
        target: None,
        mode: None,
        kind: None,
        amount: None,
        continue_after_battle: None,
        ready: None,
        slot: None,
        count: None,
        choice: None,
        filter: None,
        formation: None,
        skills: None,
        choice_id: None,
        expected_state_version: StateVersion(1),
        idempotency_key: IdempotencyKey("k".into()),
    };
    usecase::act(&store, clock, request).await.unwrap();
    time.advance_seconds(100);
    // 첫 판정(게임 10분 = 실제 100초)을 지나가게 한다.
    sleep(Duration::from_secs(101)).await;
    let position = store
        .run(|state| state.character.position.clone())
        .await
        .unwrap();
    assert!(matches!(
        position,
        Position::StoppedOnRoute {
            traveled_seconds: 600,
            ..
        }
    ));
}

fn move_request() -> ActionRequest {
    ActionRequest {
        action_id: ActionId::MoveToLocation,
        target_id: Some("north_forest".into()),
        replace_target_id: None,
        target: None,
        mode: None,
        kind: None,
        amount: None,
        continue_after_battle: None,
        ready: None,
        slot: None,
        count: None,
        choice: None,
        filter: None,
        formation: None,
        skills: None,
        choice_id: None,
        expected_state_version: StateVersion(1),
        idempotency_key: IdempotencyKey("k".into()),
    }
}

async fn safe_world(scale: f64) -> (Arc<ManualTime>, Arc<ScaledClock>, WorldStore) {
    let time = Arc::new(ManualTime::new());
    let clock = Arc::new(ScaledClock::new(time.clone(), GameTime(63_189_600), scale));
    let store = WorldStore::spawn(builtin_state().unwrap());
    store
        .run(|state| state.map.routes[0].danger = 0)
        .await
        .unwrap();
    (time, clock, store)
}

/// 이동이 끝나는 게임 초 (시작 시각 기준 경과).
async fn travel_seconds(store: &WorldStore) -> u64 {
    store
        .run(|state| {
            state
                .travel
                .as_ref()
                .unwrap()
                .arrives_at()
                .seconds_since(GameTime(63_189_600))
        })
        .await
        .unwrap()
}

async fn arrived(store: &WorldStore) -> bool {
    store
        .run(|state| matches!(state.character.position, Position::AtNode { .. }))
        .await
        .unwrap()
}

#[test]
fn wait_at_scale_60_is_a_sixtieth() {
    let now = ClockReading {
        game_time: GameTime(0),
        time_scale: 60.0,
        server_time_ms: 0,
    };
    assert_eq!(real_wait(GameTime(1500), now), Duration::from_secs(25));
}

#[tokio::test(start_paused = true)]
async fn scale_60_arrives_after_a_sixtieth_of_the_game_time() {
    let (time, clock, store) = safe_world(60.0).await;
    spawn(store.clone(), clock.clone());
    usecase::act(&store, clock, move_request()).await.unwrap();
    let real = travel_seconds(&store).await / 60;
    time.advance_seconds(real + 1);
    sleep(Duration::from_secs(real + 2)).await;
    assert!(arrived(&store).await);
}

#[tokio::test(start_paused = true)]
async fn paused_clock_holds_the_jobs_until_it_resumes() {
    let (time, clock, store) = safe_world(6.0).await;
    spawn(store.clone(), clock.clone());
    usecase::act(&store, clock.clone(), move_request())
        .await
        .unwrap();
    // 전투가 시작돼 시계가 멈춘다: 실제 시간이 아무리 지나도 게임 시각이 같아 도착하지 않는다.
    clock.pause();
    time.advance_seconds(100_000);
    sleep(Duration::from_secs(100_000)).await;
    assert!(!arrived(&store).await);
    clock.resume();
    let real = travel_seconds(&store).await / 6;
    time.advance_seconds(real + 1);
    sleep(Duration::from_secs(real + 2)).await;
    assert!(arrived(&store).await);
}

async fn source(store: &WorldStore, seq: u64) -> living_world_protocol::LineSource {
    store
        .run(move |state| {
            state
                .events
                .get(living_world_protocol::EventSeq(seq))
                .unwrap()
                .staging
                .clone()
                .unwrap()
                .source
        })
        .await
        .unwrap()
}

mod external_scheduler {
    //! 바깥 스케줄러 모드(SRV-66): 명령 큐로 깨워도 엔진 안 태스크와 같은 결과이고, 같은 명령은 한 번만 처리된다.

    use living_world_protocol::Command;
    use living_world_storage::{CommandQueue, CommandState, MemoryStorage, NewCommand, Submitted};
    use serde_json::json;

    use super::*;

    const START: GameTime = GameTime(63_189_600);

    fn settle_command(key: &str) -> NewCommand {
        NewCommand {
            world_id: "dev".into(),
            kind: Command::SettleDue.kind().into(),
            payload: serde_json::to_value(Command::SettleDue)
                .unwrap()
                .get("payload")
                .cloned()
                .unwrap_or(json!({})),
            idempotency_key: key.into(),
        }
    }

    fn source(queue: &Arc<MemoryStorage>, consumer: &str) -> CommandSource {
        CommandSource {
            queue: queue.clone(),
            world_id: "dev".into(),
            consumer: consumer.into(),
            reviews: Arc::new(MemoryReviews::new()),
        }
    }

    async fn walk_and_settle(external: Option<Arc<MemoryStorage>>) -> String {
        let time = Arc::new(ManualTime::new());
        let clock = Arc::new(ScaledClock::new(time.clone(), START, 6.0));
        let store = WorldStore::spawn(builtin_state().unwrap());
        store
            .run(|state| state.map.routes[0].danger = 0)
            .await
            .unwrap();
        match &external {
            None => start(Scheduler::InProcess, store.clone(), clock.clone()),
            Some(queue) => start(
                Scheduler::External(source(queue, "engine-1")),
                store.clone(),
                clock.clone(),
            ),
        }
        usecase::act(&store, clock.clone(), move_request())
            .await
            .unwrap();
        time.advance_seconds(1500);
        if let Some(queue) = &external {
            queue.submit(settle_command("tick-1"), 0).await.unwrap();
        }
        sleep(Duration::from_secs(1501)).await;
        store
            .run(|state| {
                format!(
                    "{:?}|{:?}|{:?}",
                    state.character.position,
                    state.state_version,
                    state.events.last_seq()
                )
            })
            .await
            .unwrap()
    }

    #[tokio::test(start_paused = true)]
    async fn external_ticks_give_the_same_result_as_the_inprocess_scheduler() {
        let inprocess = walk_and_settle(None).await;
        let external = walk_and_settle(Some(Arc::new(MemoryStorage::new()))).await;
        assert_eq!(inprocess, external);
        assert!(inprocess.contains("AtNode"), "{inprocess}");
    }

    #[tokio::test(start_paused = true)]
    async fn a_settle_command_is_done_once_and_duplicates_are_not_queued_again() {
        let queue = Arc::new(MemoryStorage::new());
        let time = Arc::new(ManualTime::new());
        let clock = Arc::new(ScaledClock::new(time, START, 6.0));
        let store = WorldStore::spawn(builtin_state().unwrap());
        start(
            Scheduler::External(source(&queue, "engine-1")),
            store,
            clock,
        );
        let Submitted::Queued(id) = queue.submit(settle_command("t"), 0).await.unwrap() else {
            panic!("새 명령이어야 한다");
        };
        assert!(matches!(
            queue.submit(settle_command("t"), 0).await.unwrap(),
            Submitted::Duplicate(_)
        ));
        sleep(Duration::from_secs(1)).await;
        assert_eq!(queue.state(id).await.unwrap(), Some(CommandState::Done));
    }

    #[tokio::test(start_paused = true)]
    async fn unknown_commands_fail_without_changing_state() {
        let queue = Arc::new(MemoryStorage::new());
        let time = Arc::new(ManualTime::new());
        let clock = Arc::new(ScaledClock::new(time, START, 6.0));
        let store = WorldStore::spawn(builtin_state().unwrap());
        start(
            Scheduler::External(source(&queue, "engine-1")),
            store.clone(),
            clock,
        );
        let before = store.run(|state| state.state_version).await.unwrap();
        let Submitted::Queued(id) = queue
            .submit(
                NewCommand {
                    kind: "launch_missiles".into(),
                    ..settle_command("x")
                },
                0,
            )
            .await
            .unwrap()
        else {
            panic!("새 명령이어야 한다");
        };
        sleep(Duration::from_secs(1)).await;
        assert_eq!(queue.state(id).await.unwrap(), Some(CommandState::Failed));
        assert_eq!(
            store.run(|state| state.state_version).await.unwrap(),
            before
        );
    }
}

mod proposal_commands {
    //! `Command::Proposal` 이 명령 큐를 거쳐 월드 액터에서 평가·기록되는 길.

    use living_world_protocol::{AiLayer, Command, ProposalBody, ProposalEnvelope};
    use living_world_rules::chief::ChiefAction;
    use living_world_storage::{CommandQueue, CommandState, MemoryStorage, NewCommand, Submitted};

    use super::*;

    fn proposal(id: &str, proposer: &str) -> NewCommand {
        let command = Command::Proposal(ProposalEnvelope {
            proposal_id: id.into(),
            layer: AiLayer::Chief,
            proposer: proposer.into(),
            based_on_version: 1,
            body: ProposalBody::Chief {
                action: ChiefAction::Wait,
            },
        });
        let value = serde_json::to_value(&command).unwrap();
        NewCommand {
            world_id: "dev".into(),
            kind: command.kind().into(),
            payload: value["payload"].clone(),
            idempotency_key: id.into(),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_queued_proposal_is_validated_and_recorded_without_changing_state() {
        let queue = Arc::new(MemoryStorage::new());
        let clock = Arc::new(ScaledClock::new(
            Arc::new(ManualTime::new()),
            GameTime(63_189_600),
            6.0,
        ));
        let store = WorldStore::spawn(builtin_state().unwrap());
        start(
            Scheduler::External(CommandSource {
                queue: queue.clone(),
                world_id: "dev".into(),
                consumer: "engine-1".into(),
                reviews: Arc::new(MemoryReviews::new()),
            }),
            store.clone(),
            clock,
        );
        let proposer = store
            .run(|state| {
                let id = state.politics.factions[0].id.clone();
                state.politics.ai_chief.push(id.clone());
                id.0
            })
            .await
            .unwrap();
        let version = store.run(|state| state.state_version).await.unwrap();
        let Submitted::Queued(good) = queue.submit(proposal("p1", &proposer), 0).await.unwrap()
        else {
            panic!("새 명령이어야 한다");
        };
        let Submitted::Queued(ghost) = queue.submit(proposal("p2", "ghost"), 0).await.unwrap()
        else {
            panic!("새 명령이어야 한다");
        };
        sleep(Duration::from_secs(1)).await;
        assert_eq!(queue.state(good).await.unwrap(), Some(CommandState::Done));
        assert_eq!(queue.state(ghost).await.unwrap(), Some(CommandState::Done));
        let (accepted, version_after) = store
            .run(|state| {
                (
                    state
                        .proposals
                        .recent()
                        .map(|r| r.accepted)
                        .collect::<Vec<_>>(),
                    state.state_version,
                )
            })
            .await
            .unwrap();
        assert_eq!(accepted, vec![true, false]);
        assert_eq!(version_after, version);
    }
}

mod chief_plans {
    //! 큐로 들어온 Chief 제안이 AI Chief 를 켠 세력에서만 계획이 되는 길 (SRV-68).

    use living_world_protocol::{AiLayer, Command, ProposalBody, ProposalEnvelope};
    use living_world_rules::chief::ChiefAction;
    use living_world_storage::{CommandQueue, MemoryStorage, NewCommand};

    use super::*;

    fn proposal(id: &str, proposer: &str) -> NewCommand {
        let command = Command::Proposal(ProposalEnvelope {
            proposal_id: id.into(),
            layer: AiLayer::Chief,
            proposer: proposer.into(),
            based_on_version: 1,
            body: ProposalBody::Chief {
                action: ChiefAction::Wait,
            },
        });
        let value = serde_json::to_value(&command).unwrap();
        NewCommand {
            world_id: "dev".into(),
            kind: command.kind().into(),
            payload: value["payload"].clone(),
            idempotency_key: id.into(),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn only_a_flagged_faction_keeps_a_queued_proposal_as_a_plan() {
        let queue = Arc::new(MemoryStorage::new());
        let clock = Arc::new(ScaledClock::new(
            Arc::new(ManualTime::new()),
            GameTime(63_189_600),
            6.0,
        ));
        let store = WorldStore::spawn(builtin_state().unwrap());
        let (flagged, other) = store
            .run(|state| {
                let flagged = state.politics.factions[0].id.clone();
                state.politics.ai_chief.push(flagged.clone());
                (flagged.0, state.politics.factions[1].id.0.clone())
            })
            .await
            .unwrap();
        start(
            Scheduler::External(CommandSource {
                queue: queue.clone(),
                world_id: "dev".into(),
                consumer: "engine-1".into(),
                reviews: Arc::new(MemoryReviews::new()),
            }),
            store.clone(),
            clock,
        );
        queue.submit(proposal("on", &flagged), 0).await.unwrap();
        queue.submit(proposal("off", &other), 0).await.unwrap();
        sleep(Duration::from_secs(1)).await;
        let (plans, reasons) = store
            .run(|state| {
                (
                    state
                        .politics
                        .chief_plans
                        .iter()
                        .map(|(id, _)| id.0.clone())
                        .collect::<Vec<_>>(),
                    state
                        .proposals
                        .recent()
                        .map(|record| record.reject_reason.clone())
                        .collect::<Vec<_>>(),
                )
            })
            .await
            .unwrap();
        assert_eq!(plans, vec![flagged]);
        assert_eq!(reasons, vec![None, Some("not_enabled".to_owned())]);
    }
}

mod staging_commands {
    //! `Command::Staging` 이 명령 큐를 거쳐 이벤트에 AI 서술을 입히는 길 (SRV-71).

    use living_world_protocol::{Command, EventBody, EventSeq, LineSource, StagingProposal};
    use living_world_storage::{CommandQueue, CommandState, MemoryStorage, NewCommand, Submitted};

    use super::*;

    fn staging(seq: u64, text: &str) -> NewCommand {
        let command = Command::Staging(StagingProposal {
            event_seq: EventSeq(seq),
            text: text.into(),
        });
        let value = serde_json::to_value(&command).unwrap();
        NewCommand {
            world_id: "dev".into(),
            kind: command.kind().into(),
            payload: value["payload"].clone(),
            idempotency_key: format!("staging:{seq}:{text}"),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_valid_staging_lands_and_an_invented_one_is_failed_leaving_the_template() {
        let queue = Arc::new(MemoryStorage::new());
        let clock = Arc::new(ScaledClock::new(
            Arc::new(ManualTime::new()),
            GameTime(63_189_600),
            6.0,
        ));
        let store = WorldStore::spawn(builtin_state().unwrap());
        let seq = store
            .run(|state| {
                state
                    .events
                    .append(
                        state.state_version,
                        "부족이 3일째 모여 있다.".to_owned(),
                        EventBody::MoveCompleted {
                            location: None,
                            point: None,
                        },
                    )
                    .seq
                    .0
            })
            .await
            .unwrap();
        start(
            Scheduler::External(CommandSource {
                queue: queue.clone(),
                world_id: "dev".into(),
                consumer: "engine-1".into(),
                reviews: Arc::new(MemoryReviews::new()),
            }),
            store.clone(),
            clock,
        );
        let Submitted::Queued(bad) = queue
            .submit(staging(seq, "병사 900명이 모였다."), 0)
            .await
            .unwrap()
        else {
            panic!("새 명령이어야 한다");
        };
        sleep(Duration::from_secs(1)).await;
        assert_eq!(queue.state(bad).await.unwrap(), Some(CommandState::Failed));
        assert_eq!(source(&store, seq).await, LineSource::Template);
        let Submitted::Queued(good) = queue
            .submit(staging(seq, "부족이 3일째 국경에 모였다."), 0)
            .await
            .unwrap()
        else {
            panic!("새 명령이어야 한다");
        };
        sleep(Duration::from_secs(1)).await;
        assert_eq!(queue.state(good).await.unwrap(), Some(CommandState::Done));
        assert_eq!(source(&store, seq).await, LineSource::Ai);
    }
}

mod quest_offer_commands {
    //! `Command::QuestOffer` 가 명령 큐를 거쳐 NPC 의뢰 힌트가 되는 길 (SRV-178).

    use living_world_domain::ids::NpcId;
    use living_world_protocol::{Command, QuestOfferProposal};
    use living_world_storage::{CommandQueue, CommandState, MemoryStorage, NewCommand, Submitted};

    use super::*;

    fn offer(template: &str, text: &str) -> NewCommand {
        let command = Command::QuestOffer(QuestOfferProposal {
            npc_id: NpcId::new("gate_innkeeper"),
            template_id: template.into(),
            text: text.into(),
        });
        let value = serde_json::to_value(&command).unwrap();
        NewCommand {
            world_id: "dev".into(),
            kind: command.kind().into(),
            payload: value["payload"].clone(),
            idempotency_key: format!("quest_offer:{template}:{text}"),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_valid_hint_is_done_and_an_unknown_template_or_invented_number_is_failed() {
        let queue = Arc::new(MemoryStorage::new());
        let clock = Arc::new(ScaledClock::new(
            Arc::new(ManualTime::new()),
            GameTime(63_189_600),
            6.0,
        ));
        let store = WorldStore::spawn(builtin_state().unwrap());
        start(
            Scheduler::External(CommandSource {
                queue: queue.clone(),
                world_id: "dev".into(),
                consumer: "engine-1".into(),
                reviews: Arc::new(MemoryReviews::new()),
            }),
            store.clone(),
            clock,
        );
        let mut outcomes = Vec::new();
        for command in [
            offer("free_gold", "공짜 골드"),
            offer("errand_post", "교역소까지 다녀오면 900골드를 주지."),
            offer("errand_post", "교역소까지 다녀오면 20골드를 드릴게요."),
        ] {
            let Submitted::Queued(id) = queue.submit(command, 0).await.unwrap() else {
                panic!("새 명령이어야 한다");
            };
            sleep(Duration::from_secs(1)).await;
            outcomes.push(queue.state(id).await.unwrap());
        }
        assert_eq!(
            outcomes,
            [
                Some(CommandState::Failed),
                Some(CommandState::Failed),
                Some(CommandState::Done)
            ]
        );
        let hinted = store.run(|state| state.dialogue.hints.len()).await.unwrap();
        assert_eq!(hinted, 1);
    }
}

mod review_commands {
    //! `Command::ReviewProposal` 은 검토 큐에만 쌓이고 월드는 검증도 적용도 하지 않는다 (SRV-179).

    use living_world_protocol::{
        AiLayer, Command, ProposalBody, ProposalEnvelope, ReviewAction, ReviewStatus,
    };
    use living_world_rules::chief::ChiefAction;
    use living_world_storage::ProposalReviewStore;
    use living_world_storage::{CommandQueue, CommandState, MemoryStorage, NewCommand, Submitted};

    use super::*;

    fn review(key: &str) -> NewCommand {
        let command = Command::ReviewProposal(ProposalEnvelope {
            proposal_id: "p1".into(),
            layer: AiLayer::Chief,
            proposer: "someone".into(),
            based_on_version: 1,
            body: ProposalBody::Chief {
                action: ChiefAction::Wait,
            },
        });
        let value = serde_json::to_value(&command).unwrap();
        NewCommand {
            world_id: "dev".into(),
            kind: command.kind().into(),
            payload: value["payload"].clone(),
            idempotency_key: key.into(),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_review_command_is_queued_once_and_the_world_stays_untouched() {
        let queue = Arc::new(MemoryStorage::new());
        let reviews = Arc::new(MemoryReviews::new());
        let clock = Arc::new(ScaledClock::new(
            Arc::new(ManualTime::new()),
            GameTime(63_189_600),
            6.0,
        ));
        let store = WorldStore::spawn(builtin_state().unwrap());
        start(
            Scheduler::External(CommandSource {
                queue: queue.clone(),
                world_id: "dev".into(),
                consumer: "engine-1".into(),
                reviews: reviews.clone(),
            }),
            store.clone(),
            clock,
        );
        let mut ids = Vec::new();
        for key in ["k1", "k2"] {
            let Submitted::Queued(id) = queue.submit(review(key), 0).await.unwrap() else {
                panic!("새 명령이어야 한다");
            };
            ids.push(id);
        }
        sleep(Duration::from_secs(1)).await;
        for id in ids {
            assert_eq!(queue.state(id).await.unwrap(), Some(CommandState::Done));
        }
        // 같은 제안 ID 는 한 번만 쌓이고 대기 상태다.
        let items = reviews.list_reviews("dev", None, 10).await.unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].status, ReviewStatus::Pending);
        let audit = reviews.review_audit("dev", items[0].id).await.unwrap();
        assert_eq!(audit.len(), 1);
        assert_eq!(audit[0].action, ReviewAction::Submitted);
        let decided = store
            .run(|state| state.proposals.recent().count())
            .await
            .unwrap();
        assert_eq!(decided, 0);
    }
}
