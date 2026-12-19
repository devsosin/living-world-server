//! 파티 공동 이동 (D-187, #131): 제안 → 30초 준비 확인 → 준비한 멤버만 출발 → 가장 느린 멤버의 시간표 → 파티 단위 판정 한 번.

use living_world_domain::EntityId;
use living_world_domain::ids::LocationId;
use living_world_domain::map::MapPoint;
use living_world_domain::time::GameTime;
use living_world_protocol::{
    ActionId, EventBody, MoveEnd, MoveMode, PartyMoveState, PartyMoveView, Snapshot,
};
use living_world_rules::movement::resting_point;
use living_world_rules::party::READY_CHECK_MS;

use super::*;
use crate::world::usecase::convoy;
use crate::world::usecase::settle::settle_due;

impl Rig {
    async fn send(
        &self,
        who: usize,
        action: ActionId,
        edit: impl FnOnce(&mut ActionRequest),
    ) -> Result<(), WorldError> {
        let version = self.snap(who).await.state_version.0;
        let key = format!("{who}-{action:?}-{version}");
        let mut body = request(action, None, version, &key);
        edit(&mut body);
        act(seat(self, who), self.clock.clone(), body)
            .await
            .map(drop)
    }

    /// 파티장(0)이 `target` 으로 제안한다.
    async fn propose(&self, target: MapPoint) -> Result<(), WorldError> {
        self.send(0, ActionId::PartyProposeMove, |body| {
            body.target = Some(target);
        })
        .await
    }

    async fn ready(&self, who: usize, id: &str, ready: bool) -> Result<(), WorldError> {
        let id = id.to_owned();
        self.send(who, ActionId::PartyReady, move |body| {
            body.target_id = Some(id);
            body.ready = Some(ready);
        })
        .await
    }

    async fn proposal(&self, who: usize) -> PartyMoveView {
        self.snap(who)
            .await
            .party
            .unwrap()
            .travel
            .expect("진행 중인 이동")
    }

    /// 파티 틱 (준비 확인 마감을 처리한다).
    async fn tick(&self) {
        let now = self.clock.now();
        self.store.run(move |state| tick(state, now)).await.unwrap();
    }

    /// 실시간 `ms` 가 지난다.
    fn wait(&self, ms: u64) {
        self.time.advance_ms(ms);
    }

    /// 캐릭터가 이동 중인가 (각자의 `Travel`).
    async fn moving(&self, ids: &'static [u64]) -> Vec<bool> {
        self.store
            .run(move |state| {
                ids.iter()
                    .map(|&id| state.personal_of(id).unwrap().travel.is_some())
                    .collect()
            })
            .await
            .unwrap()
    }

    /// 게임 시각이 `at` 이 될 때까지 시계를 돌려 정산한다.
    async fn settle_until(&self, at: GameTime) {
        while self.clock.now().game_time < at {
            self.wait(1_000);
        }
        let now = self.clock.now().game_time;
        self.store
            .run(move |state| settle_due(state, now))
            .await
            .unwrap();
    }
}

/// 시작 자리에서 가장 가까운 다른 장소의 좌표.
async fn target(rig: &Rig) -> MapPoint {
    rig.store
        .run(|state| {
            let here = resting_point(&state.map, &state.character.position).unwrap();
            state
                .map
                .locations
                .iter()
                .map(|place| place.point)
                .filter(|point| *point != here)
                .min_by(|a, b| here.distance(*a).total_cmp(&here.distance(*b)))
                .unwrap()
        })
        .await
        .unwrap()
}

fn moves(events: &[EventBody]) -> Vec<&EventBody> {
    events
        .iter()
        .filter(|body| {
            matches!(
                body,
                EventBody::PartyMoveProposed { .. }
                    | EventBody::PartyMoveReady { .. }
                    | EventBody::PartyMoveDeparted { .. }
                    | EventBody::PartyMoveEnded { .. }
            )
        })
        .collect()
}

async fn party_of_three() -> Rig {
    let rig = rig(3);
    rig.join(0, 1).await;
    rig.join(0, 2).await;
    rig
}

#[tokio::test]
async fn the_leader_proposes_and_every_member_sees_the_ready_check() {
    let rig = party_of_three().await;
    let target = target(&rig).await;
    let before = rig.snap(0).await.available_actions;
    assert!(before.contains(&ActionId::PartyProposeMove));
    assert!(!before.contains(&ActionId::PartyReady));
    rig.propose(target).await.unwrap();
    let start = rig.now_ms().await;
    for who in 0..3 {
        let view = rig.proposal(who).await;
        assert_eq!(view.state, PartyMoveState::ReadyCheck);
        assert_eq!(view.target, target);
        assert_eq!(view.mode, MoveMode::Walk);
        assert_eq!(view.ready, Some(vec![EntityId(IDS[0])]));
        assert_eq!(view.deadline_ms, Some(start + READY_CHECK_MS));
        assert!(view.speed_kmh > 0.0);
        assert!(view.participants.is_none());
        let events = rig.events(who).await;
        assert!(matches!(
            moves(&events).last(),
            Some(EventBody::PartyMoveProposed { .. })
        ));
    }
    // 답할 수 있는 건 멤버, 제안은 한 번에 하나.
    assert!(
        rig.snap(1)
            .await
            .available_actions
            .contains(&ActionId::PartyReady)
    );
    let after = rig.snap(0).await.available_actions;
    assert!(after.contains(&ActionId::PartyReady));
    assert!(!after.contains(&ActionId::PartyProposeMove));
    let again = rig.propose(target).await.unwrap_err();
    assert_eq!(code(again), ErrorCode::InvalidAction);
}

#[tokio::test]
async fn only_the_leader_may_propose_and_a_lone_leader_has_nobody_to_take() {
    let rig = party_of_three().await;
    let target = target(&rig).await;
    let error = rig
        .send(1, ActionId::PartyProposeMove, |body| {
            body.target = Some(target)
        })
        .await
        .unwrap_err();
    assert_eq!(code(error), ErrorCode::NotPartyLeader);
    assert!(
        !rig.snap(1)
            .await
            .available_actions
            .contains(&ActionId::PartyProposeMove)
    );
    // 멤버가 모두 끊기면 함께 갈 사람이 없다.
    let t0 = rig.now_ms().await;
    for who in [1, 2] {
        seat(&rig, who)
            .run(move |state| {
                super::super::connected(state, t0);
                super::super::disconnected(state, t0);
            })
            .await
            .unwrap();
    }
    let error = rig.propose(target).await.unwrap_err();
    assert_eq!(code(error), ErrorCode::InvalidAction);
    assert!(
        !rig.snap(0)
            .await
            .available_actions
            .contains(&ActionId::PartyProposeMove)
    );
}

#[tokio::test]
async fn an_unreachable_destination_is_refused_like_a_normal_move() {
    let rig = party_of_three().await;
    let error = rig.propose(MapPoint { x: -5.0, y: 0.0 }).await.unwrap_err();
    assert_eq!(code(error), ErrorCode::InvalidAction);
    assert!(rig.snap(0).await.party.unwrap().travel.is_none());
}

#[tokio::test]
async fn everyone_ready_sets_out_at_once_with_one_shared_course() {
    let rig = party_of_three().await;
    let target = target(&rig).await;
    rig.propose(target).await.unwrap();
    let id = rig.proposal(1).await.move_id;
    rig.ready(1, &id, true).await.unwrap();
    assert_eq!(rig.moving(&IDS[..3]).await, vec![false; 3]);
    rig.ready(2, &id, true).await.unwrap();
    assert_eq!(rig.moving(&IDS[..3]).await, vec![true; 3]);
    let together = rig
        .store
        .run(|state| convoy::of(state, IDS[0]))
        .await
        .unwrap();
    assert_eq!(together, IDS[..3].to_vec());
    for who in 0..3 {
        let view = rig.proposal(who).await;
        assert_eq!(view.state, PartyMoveState::Departed);
        assert_eq!(view.participants.as_ref().unwrap().len(), 3);
        assert!(view.move_id.starts_with("pm_d"));
        assert!(view.ready.is_none() && view.deadline_ms.is_none());
        let events = rig.events(who).await;
        let departed = moves(&events)
            .into_iter()
            .find_map(|body| match body {
                EventBody::PartyMoveDeparted { stayed, .. } => Some(stayed.clone()),
                _ => None,
            })
            .expect("출발 이벤트");
        assert!(departed.is_empty());
        assert!(
            events
                .iter()
                .any(|body| matches!(body, EventBody::MoveStarted { .. }))
        );
        let snap: Snapshot = rig.snap(who).await;
        assert!(snap.movement.is_some());
        assert!(snap.available_actions.contains(&ActionId::PartySplit));
    }
    // 준비 확인은 끝났다: 이전 번호로 답하면 거절.
    let late = rig.ready(1, &id, true).await.unwrap_err();
    assert_eq!(code(late), ErrorCode::TargetNotFound);
}

#[tokio::test]
async fn at_the_deadline_only_the_ready_leave_and_the_rest_stay_in_the_party_in_place() {
    let rig = party_of_three().await;
    let target = target(&rig).await;
    rig.propose(target).await.unwrap();
    let id = rig.proposal(1).await.move_id;
    rig.ready(1, &id, true).await.unwrap();
    // 마감 전에는 출발하지 않는다.
    rig.wait(READY_CHECK_MS - 1);
    rig.tick().await;
    assert_eq!(rig.moving(&IDS[..3]).await, vec![false; 3]);
    rig.wait(1);
    rig.tick().await;
    assert_eq!(rig.moving(&IDS[..3]).await, vec![true, true, false]);
    // 남은 사람은 파티에 그대로 있고 제자리다.
    let stayed = rig.snap(2).await;
    assert_eq!(stayed.party.as_ref().unwrap().members.len(), 3);
    assert!(stayed.movement.is_none());
    assert!(stayed.party.unwrap().travel.is_none());
    let events = rig.events(2).await;
    let left = moves(&events)
        .into_iter()
        .find_map(|body| match body {
            EventBody::PartyMoveDeparted { stayed, travel } => {
                Some((stayed.clone(), travel.participants.clone()))
            }
            _ => None,
        })
        .expect("남은 사람도 출발을 안다");
    assert_eq!(left.0, vec![EntityId(IDS[2])]);
    assert_eq!(left.1, Some(vec![EntityId(IDS[0]), EntityId(IDS[1])]));
    assert!(
        !events
            .iter()
            .any(|body| matches!(body, EventBody::MoveStarted { .. }))
    );
}

#[tokio::test]
async fn an_answer_can_be_taken_back_and_a_stranger_cannot_answer() {
    let rig = party_of_three().await;
    let target = target(&rig).await;
    rig.propose(target).await.unwrap();
    let id = rig.proposal(1).await.move_id;
    rig.ready(1, &id, true).await.unwrap();
    assert_eq!(rig.proposal(0).await.ready.unwrap().len(), 2);
    rig.ready(1, &id, false).await.unwrap();
    assert_eq!(rig.proposal(0).await.ready.unwrap(), vec![EntityId(IDS[0])]);
    let events = rig.events(2).await;
    assert!(
        moves(&events)
            .iter()
            .filter(|body| matches!(body, EventBody::PartyMoveReady { .. }))
            .count()
            == 2
    );
    let wrong = rig.ready(1, "pm_999", true).await.unwrap_err();
    assert_eq!(code(wrong), ErrorCode::TargetNotFound);
    let garbled = rig.ready(1, "nonsense", true).await.unwrap_err();
    assert_eq!(code(garbled), ErrorCode::TargetNotFound);
}

#[tokio::test]
async fn splitting_off_stops_only_my_move_and_keeps_me_in_the_party() {
    let rig = party_of_three().await;
    let target = target(&rig).await;
    rig.propose(target).await.unwrap();
    let id = rig.proposal(1).await.move_id;
    rig.ready(1, &id, true).await.unwrap();
    rig.ready(2, &id, true).await.unwrap();
    let departed = rig.proposal(2).await.move_id;
    // 번호가 틀리면 거절.
    let wrong = rig
        .send(2, ActionId::PartySplit, |body| {
            body.target_id = Some("pm_d1".into())
        })
        .await
        .unwrap_err();
    assert_eq!(code(wrong), ErrorCode::TargetNotFound);
    rig.wait(1_000);
    rig.send(2, ActionId::PartySplit, move |body| {
        body.target_id = Some(departed)
    })
    .await
    .unwrap();
    assert_eq!(rig.moving(&IDS[..3]).await, vec![true, true, false]);
    let snap = rig.snap(2).await;
    assert!(snap.party.as_ref().unwrap().members.len() == 3);
    assert!(snap.party.unwrap().travel.is_none());
    assert!(matches!(
        moves(&rig.events(2).await).last(),
        Some(EventBody::PartyMoveEnded {
            reason: MoveEnd::Split,
            ..
        })
    ));
    // 남은 둘은 계속 함께 간다.
    let together = rig
        .store
        .run(|state| convoy::of(state, IDS[0]))
        .await
        .unwrap();
    assert_eq!(together, IDS[..2].to_vec());
    // 함께 가는 중이 아니면 따로 가기는 없다.
    let again = rig
        .send(2, ActionId::PartySplit, |body| {
            body.target_id = Some("pm_d1".into())
        })
        .await
        .unwrap_err();
    assert_eq!(code(again), ErrorCode::TargetNotFound);
}

#[tokio::test]
async fn when_the_first_member_splits_off_the_next_one_rolls_for_the_party() {
    let rig = party_of_three().await;
    let target = target(&rig).await;
    rig.propose(target).await.unwrap();
    let id = rig.proposal(1).await.move_id;
    rig.ready(1, &id, true).await.unwrap();
    rig.ready(2, &id, true).await.unwrap();
    let departed = rig.proposal(0).await.move_id;
    rig.send(0, ActionId::PartySplit, move |body| {
        body.target_id = Some(departed)
    })
    .await
    .unwrap();
    let who_leads = rig
        .store
        .run(|state| convoy::of(state, IDS[1]))
        .await
        .unwrap();
    assert_eq!(who_leads, vec![IDS[1], IDS[2]]);
    // 첫 멤버가 빠져도 나머지는 도착까지 함께 가 판정을 한 번만 굴린다.
    let arrives = rig
        .store
        .run(|state| {
            state
                .personal_of(IDS[1])
                .unwrap()
                .travel
                .as_ref()
                .unwrap()
                .arrives_at()
        })
        .await
        .unwrap();
    rig.settle_until(arrives).await;
    assert_eq!(rig.moving(&IDS[..3]).await, vec![false; 3]);
}

#[tokio::test]
async fn leaving_the_party_cancels_a_check_and_cancelled_tells_everyone() {
    let rig = party_of_three().await;
    let target = target(&rig).await;
    rig.propose(target).await.unwrap();
    rig.send(0, ActionId::PartyDisband, |_| {}).await.unwrap();
    assert!(rig.snap(1).await.party.is_none());
    // 해산 때는 `party_updated` 가 알리므로 멤버에게 취소 이벤트를 따로 보내지 않는다 (파티가 이미 없다).
    let rig = party_of_three().await;
    rig.propose(target).await.unwrap();
    rig.send(0, ActionId::PartyTransfer, |body| {
        body.target_id = Some(IDS[1].to_string());
    })
    .await
    .unwrap();
    // 제안자가 파티장을 넘겨도 확인은 이어진다 (제안자는 멤버로 남는다).
    assert!(rig.snap(2).await.party.unwrap().travel.is_some());
}

#[tokio::test]
async fn someone_who_walked_off_after_answering_stays_behind() {
    let rig = party_of_three().await;
    let target = target(&rig).await;
    rig.propose(target).await.unwrap();
    let id = rig.proposal(1).await.move_id;
    rig.ready(2, &id, true).await.unwrap();
    // 준비한 뒤 혼자 길을 떠난 멤버는 출발 명단에서 빠진다 (자리가 바뀌었다).
    rig.send(2, ActionId::MoveToPoint, |body| {
        body.target = Some(target);
        body.mode = Some(MoveMode::Run);
    })
    .await
    .unwrap();
    rig.ready(1, &id, true).await.unwrap();
    let together = rig
        .store
        .run(|state| convoy::of(state, IDS[0]))
        .await
        .unwrap();
    assert_eq!(together, IDS[..2].to_vec());
    let events = rig.events(0).await;
    let stayed = moves(&events)
        .into_iter()
        .find_map(|body| match body {
            EventBody::PartyMoveDeparted { stayed, .. } => Some(stayed.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(stayed, vec![EntityId(IDS[2])]);
}

/// 도착 정산까지 간 뒤의 난수 상태.
async fn rng_after_arrival(rig: &Rig) -> u64 {
    let at = rig
        .store
        .run(|state| state.travel.as_ref().unwrap().arrives_at())
        .await
        .unwrap();
    rig.settle_until(at).await;
    rig.store.run(|state| state.rng.state()).await.unwrap()
}

#[tokio::test]
async fn one_roll_per_party_not_per_member() {
    // 같은 월드·같은 길을 파티 셋이 가든 혼자 가든 난수를 쓴 횟수가 같다.
    let party = party_of_three().await;
    let alone = party_of_three().await;
    let target = target(&party).await;
    party.propose(target).await.unwrap();
    let id = party.proposal(1).await.move_id;
    party.ready(1, &id, true).await.unwrap();
    party.ready(2, &id, true).await.unwrap();
    alone
        .send(0, ActionId::MoveToPoint, |body| body.target = Some(target))
        .await
        .unwrap();
    assert_eq!(
        rng_after_arrival(&party).await,
        rng_after_arrival(&alone).await
    );
    // 도착도 함께: 셋 모두 목적지에 서 있다.
    assert_eq!(party.moving(&IDS[..3]).await, vec![false; 3]);
    let at = party
        .store
        .run(|state| {
            (0..3)
                .map(|n| {
                    state
                        .personal_of(IDS[n])
                        .unwrap()
                        .character
                        .position
                        .clone()
                })
                .collect::<Vec<_>>()
        })
        .await
        .unwrap();
    assert_eq!(at[0], at[1]);
    assert_eq!(at[1], at[2]);
}

#[tokio::test]
async fn a_party_encounter_stops_everyone_and_only_the_roller_meets_it() {
    let rig = party_of_three().await;
    // 위험도 최고인 30분 길: 첫 판정(10분)에서 조우가 확정된다.
    let target = rig
        .store
        .run(|state| {
            state.map.routes[0].danger = 10;
            let gate = state.map.location(&LocationId::new("gate")).unwrap().point;
            let forest = state
                .map
                .locations
                .iter_mut()
                .find(|place| place.id.0 == "north_forest")
                .unwrap();
            forest.point.y = gate.y - 2.0;
            forest.point
        })
        .await
        .unwrap();
    rig.propose(target).await.unwrap();
    let id = rig.proposal(1).await.move_id;
    rig.ready(1, &id, true).await.unwrap();
    rig.ready(2, &id, true).await.unwrap();
    let first_check = rig
        .store
        .run(|state| GameTime(state.travel.as_ref().unwrap().departed_at.0 + 600))
        .await
        .unwrap();
    rig.settle_until(first_check).await;
    assert_eq!(rig.moving(&IDS[..3]).await, vec![false; 3]);
    let met: Vec<bool> = {
        let mut met = Vec::new();
        for who in 0..3 {
            let events = rig.events(who).await;
            met.push(
                events
                    .iter()
                    .any(|body| matches!(body, EventBody::EncounterStarted { .. })),
            );
        }
        met
    };
    // 판정을 굴린 파티 첫 멤버(파티장)만 조우를 받고, 나머지는 같은 자리에서 멈췄다는 알림만 받는다.
    assert_eq!(met, vec![true, false, false]);
    for who in [1, 2] {
        assert!(matches!(
            moves(&rig.events(who).await).last(),
            Some(EventBody::PartyMoveEnded {
                reason: MoveEnd::Encounter,
                ..
            })
        ));
    }
    let places = rig
        .store
        .run(|state| {
            (0..3)
                .map(|n| {
                    state
                        .personal_of(IDS[n])
                        .unwrap()
                        .character
                        .position
                        .clone()
                })
                .collect::<Vec<_>>()
        })
        .await
        .unwrap();
    assert_eq!(places[0], places[1]);
    assert_eq!(places[1], places[2]);
}

/// 전투에 함께 나가는 사람 (D-188): 조우를 만난 캐릭터가 먼저, 접속 중이고 쉬는 파티원이 가입 순서로 따른다.
#[tokio::test]
async fn battle_members_are_the_online_idle_party_members_next_to_the_roller() {
    let rig = party_of_three().await;
    let t0 = rig.now_ms().await;
    for who in 0..3 {
        seat(&rig, who)
            .run(move |state| drop(super::super::connected(state, t0)))
            .await
            .unwrap();
    }
    let members = |roller: u64| {
        rig.store
            .run(move |state| super::super::battle_members(state, roller))
    };
    assert_eq!(members(IDS[0]).await.unwrap(), vec![IDS[0], IDS[1], IDS[2]]);
    // 만난 쪽이 앞선다.
    assert_eq!(members(IDS[1]).await.unwrap(), vec![IDS[1], IDS[0], IDS[2]]);
    // 끊긴 파티원은 빠진다.
    seat(&rig, 2)
        .run(move |state| super::super::disconnected(state, t0))
        .await
        .unwrap();
    assert_eq!(members(IDS[0]).await.unwrap(), vec![IDS[0], IDS[1]]);
}
