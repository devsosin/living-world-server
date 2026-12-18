//! 주요 NPC (SRV-167·171·172): 스냅샷 `npcs_here` 는 지금 장소의 NPC 를 ID 순으로 싣고, 이동 중이거나 전투 중이면 비우거나 `can_talk` 을 끈다.

use living_world_domain::character::WeaponProficiency;
use living_world_domain::ids::{LocationId, SkillId};
use living_world_domain::item::WeaponType;
use living_world_domain::time::Position;
use living_world_protocol::{
    ActionId, ActionRequest, BattleId, CharacterJob, DialogueOutcome, ErrorCode, EventBody,
    EventSeq, NpcHere,
};

use super::fixture::{Fixture, fixture, request};
use crate::world::errors::WorldError;
use crate::world::usecase::snapshot;

async fn here(fx: &super::fixture::Fixture) -> Vec<NpcHere> {
    snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap()
        .npcs_here
}

#[tokio::test]
async fn the_gate_lists_its_three_npcs_in_id_order_and_can_talk() {
    let fx = fixture();
    let npcs = here(&fx).await;
    let ids: Vec<_> = npcs.iter().map(|npc| npc.npc_id.0.as_str()).collect();
    assert_eq!(ids, ["class_instructor", "gate_captain", "gate_innkeeper"]);
    assert!(npcs.iter().all(|npc| npc.can_talk));
    // 같은 장소를 다시 읽어도 같다.
    assert_eq!(here(&fx).await, npcs);
}

#[tokio::test]
async fn a_place_without_npcs_or_a_moving_character_sees_none() {
    let fx = fixture();
    fx.store
        .run(|state| {
            state.character.position = Position::AtNode {
                location: LocationId::new("north_forest"),
            };
        })
        .await
        .unwrap();
    assert!(here(&fx).await.is_empty());
}

#[tokio::test]
async fn npcs_are_listed_but_cannot_be_talked_to_during_a_battle() {
    let fx = fixture();
    fx.store
        .run(|state| state.battle = Some(BattleId(1)))
        .await
        .unwrap();
    let npcs = here(&fx).await;
    assert_eq!(npcs.len(), 3);
    assert!(npcs.iter().all(|npc| !npc.can_talk));
}

// --- 규칙 기반 대화 (SRV-172) ---

fn code(result: Result<(), WorldError>) -> ErrorCode {
    match result {
        Err(WorldError::Rejected(error)) => error.code,
        other => panic!("거절이어야 한다: {other:?}"),
    }
}

async fn act(fx: &Fixture, mut req: ActionRequest) -> Result<(), WorldError> {
    req.expected_state_version = fx.version().await;
    fx.act(req).await
}

fn talk(npc: &str, key: &str) -> ActionRequest {
    request(ActionId::TalkNpc, Some(npc), 0, key)
}

fn choose(dialogue: &str, choice: &str, key: &str) -> ActionRequest {
    let mut req = request(ActionId::DialogueChoose, Some(dialogue), 0, key);
    req.choice_id = Some(choice.into());
    req
}

fn end(dialogue: &str, key: &str) -> ActionRequest {
    request(ActionId::DialogueEnd, Some(dialogue), 0, key)
}

async fn events(fx: &Fixture) -> Vec<EventBody> {
    fx.store
        .run(|state| state.events.since(EventSeq(0)))
        .await
        .unwrap()
        .into_iter()
        .map(|event| event.body)
        .collect()
}

/// 가장 최근 `dialogue_line` 의 (대화 ID, 선택지 ID 들, 끝났는가).
async fn last_line(fx: &Fixture) -> (String, Vec<String>, bool) {
    events(fx)
        .await
        .into_iter()
        .rev()
        .find_map(|body| match body {
            EventBody::DialogueLine {
                dialogue_id,
                choices,
                ends,
                ..
            } => Some((
                dialogue_id,
                choices.into_iter().map(|c| c.choice_id).collect(),
                ends,
            )),
            _ => None,
        })
        .expect("dialogue_line")
}

async fn unlock_warrior(fx: &Fixture) {
    fx.store
        .run(|state| {
            state.character.weapon_proficiency.push(WeaponProficiency {
                weapon_type: WeaponType::Sword,
                counter: 30,
            });
            state.character.discover_skill(SkillId::new("power_strike"));
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn talking_opens_a_dialogue_without_changing_the_state_version() {
    let fx = fixture();
    let before = fx.version().await;
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(snap.available_actions.contains(&ActionId::TalkNpc));
    assert!(!snap.available_actions.contains(&ActionId::DialogueChoose));
    act(&fx, talk("gate_captain", "t1")).await.unwrap();
    assert_eq!(fx.version().await, before);
    let (id, choices, ends) = last_line(&fx).await;
    // 서버 조건을 통과한 NPC 의 시작 노드에는 의뢰 선택지(SRV-178)가 끝내는 선택지 앞에 더해진다.
    assert_eq!(
        choices,
        [
            "about_road",
            "about_orcs",
            "about_patrol",
            "quest_ask",
            "bye"
        ]
    );
    assert!(!ends);
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(snap.available_actions.contains(&ActionId::DialogueChoose));
    assert!(snap.available_actions.contains(&ActionId::DialogueEnd));
    assert!(id.starts_with("dlg_"));
}

#[tokio::test]
async fn a_dialogue_walks_the_tree_and_a_leaf_choice_ends_it() {
    let fx = fixture();
    act(&fx, talk("gate_captain", "t1")).await.unwrap();
    let (id, _, _) = last_line(&fx).await;
    act(&fx, choose(&id, "about_road", "c1")).await.unwrap();
    let (_, choices, _) = last_line(&fx).await;
    assert_eq!(choices, ["back", "bye"]);
    act(&fx, choose(&id, "bye", "c2")).await.unwrap();
    assert!(matches!(
        events(&fx).await.last(),
        Some(EventBody::DialogueEnded {
            outcome: Some(DialogueOutcome::Completed),
            ..
        })
    ));
    // 닫힌 대화는 더 고를 수 없다.
    assert_eq!(
        code(act(&fx, choose(&id, "back", "c3")).await),
        ErrorCode::TargetNotFound
    );
}

#[tokio::test]
async fn the_same_choice_twice_is_applied_once() {
    let fx = fixture();
    act(&fx, talk("gate_captain", "t1")).await.unwrap();
    let (id, _, _) = last_line(&fx).await;
    act(&fx, choose(&id, "about_road", "c1")).await.unwrap();
    let count = events(&fx).await.len();
    // 다른 멱등 키로 같은 선택을 되풀이해도 이벤트는 늘지 않는다.
    act(&fx, choose(&id, "about_road", "c1-again"))
        .await
        .unwrap();
    assert_eq!(events(&fx).await.len(), count);
    // 같은 키 재전송도 첫 응답을 돌려준다.
    let (_, choices, _) = last_line(&fx).await;
    assert_eq!(choices, ["back", "bye"]);
}

#[tokio::test]
async fn bad_requests_are_rejected_with_the_contract_codes() {
    let fx = fixture();
    assert_eq!(
        code(act(&fx, talk("nobody", "t0")).await),
        ErrorCode::TargetNotFound
    );
    assert_eq!(
        code(act(&fx, talk("merchant_broker", "t1")).await),
        ErrorCode::NotAtNpc
    );
    assert_eq!(
        code(act(&fx, choose("dlg_9", "bye", "c0")).await),
        ErrorCode::TargetNotFound
    );
    act(&fx, talk("gate_captain", "t2")).await.unwrap();
    let (id, _, _) = last_line(&fx).await;
    assert_eq!(
        code(act(&fx, choose(&id, "no_such_choice", "c1")).await),
        ErrorCode::InvalidAction
    );
    let mut missing = request(ActionId::DialogueChoose, Some(&id), 0, "c2");
    missing.choice_id = None;
    assert_eq!(code(act(&fx, missing).await), ErrorCode::InvalidAction);
}

#[tokio::test]
async fn ending_closes_the_dialogue_and_repeating_the_end_is_harmless() {
    let fx = fixture();
    act(&fx, talk("gate_innkeeper", "t1")).await.unwrap();
    let (id, _, _) = last_line(&fx).await;
    act(&fx, end(&id, "e1")).await.unwrap();
    assert!(matches!(
        events(&fx).await.last(),
        Some(EventBody::DialogueEnded {
            outcome: Some(DialogueOutcome::Left),
            ..
        })
    ));
    let count = events(&fx).await.len();
    act(&fx, end(&id, "e2")).await.unwrap();
    assert_eq!(events(&fx).await.len(), count);
    assert_eq!(
        code(act(&fx, end("dlg_unknown", "e3")).await),
        ErrorCode::TargetNotFound
    );
}

#[tokio::test]
async fn talking_to_another_npc_interrupts_the_open_dialogue() {
    let fx = fixture();
    act(&fx, talk("gate_captain", "t1")).await.unwrap();
    let (first, _, _) = last_line(&fx).await;
    act(&fx, talk("gate_innkeeper", "t2")).await.unwrap();
    let (second, _, _) = last_line(&fx).await;
    assert_ne!(first, second);
    let ended: Vec<_> = events(&fx)
        .await
        .into_iter()
        .filter_map(|body| match body {
            EventBody::DialogueEnded {
                dialogue_id,
                outcome,
            } => Some((dialogue_id, outcome)),
            _ => None,
        })
        .collect();
    assert_eq!(ended, [(first, Some(DialogueOutcome::Interrupted))]);
}

#[tokio::test]
async fn class_choices_only_show_when_the_requirements_are_met() {
    let fx = fixture();
    act(&fx, talk("class_instructor", "t1")).await.unwrap();
    let (id, _, _) = last_line(&fx).await;
    act(&fx, choose(&id, "ask_offer", "c1")).await.unwrap();
    // 요건 미충족: 직업 선택지는 보이지 않고 되돌아갈 길만 있다.
    let (_, choices, _) = last_line(&fx).await;
    assert_eq!(choices, ["back"]);
    assert_eq!(
        code(act(&fx, choose(&id, "pick_warrior", "c2")).await),
        ErrorCode::InvalidAction
    );
}

#[tokio::test]
async fn picking_a_class_in_dialogue_is_the_same_as_choose_class() {
    let fx = fixture();
    unlock_warrior(&fx).await;
    act(&fx, talk("class_instructor", "t1")).await.unwrap();
    let (id, _, _) = last_line(&fx).await;
    act(&fx, choose(&id, "ask_offer", "c1")).await.unwrap();
    let (_, choices, _) = last_line(&fx).await;
    assert_eq!(choices, ["pick_warrior", "back"]);
    let before = fx.version().await;
    act(&fx, choose(&id, "pick_warrior", "c2")).await.unwrap();
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(snap.character.job, CharacterJob::Warrior);
    assert!(fx.version().await > before);
    let all = events(&fx).await;
    assert!(
        all.iter()
            .any(|body| matches!(body, EventBody::ClassChosen { .. }))
    );
    // 대화는 확인 대사(`chosen`, 선택지 없음)로 끝난다.
    let (_, choices, ends) = last_line(&fx).await;
    assert!(choices.is_empty() && ends);
    assert!(matches!(
        all.last(),
        Some(EventBody::DialogueEnded {
            outcome: Some(DialogueOutcome::Completed),
            ..
        })
    ));
    // 같은 선택을 되풀이해도 직업은 한 번만 바뀐다.
    act(&fx, choose(&id, "pick_warrior", "c3")).await.unwrap();
    assert_eq!(
        events(&fx)
            .await
            .iter()
            .filter(|body| matches!(body, EventBody::ClassChosen { .. }))
            .count(),
        1
    );
}

#[tokio::test]
async fn dialogue_is_refused_in_a_battle_and_away_from_the_npc() {
    let fx = fixture();
    act(&fx, talk("gate_captain", "t1")).await.unwrap();
    let (id, _, _) = last_line(&fx).await;
    fx.store
        .run(|state| state.battle = Some(BattleId(1)))
        .await
        .unwrap();
    assert_eq!(
        code(act(&fx, talk("gate_innkeeper", "t2")).await),
        ErrorCode::InvalidAction
    );
    assert_eq!(
        code(act(&fx, choose(&id, "bye", "c1")).await),
        ErrorCode::InvalidAction
    );
    fx.store
        .run(|state| {
            state.battle = None;
            state.character.position = Position::AtNode {
                location: LocationId::new("north_forest"),
            };
        })
        .await
        .unwrap();
    assert_eq!(
        code(act(&fx, choose(&id, "bye", "c2")).await),
        ErrorCode::NotAtNpc
    );
    // 장소를 떠나도 닫을 수는 있다.
    act(&fx, end(&id, "e1")).await.unwrap();
}

#[tokio::test]
async fn the_same_inputs_give_the_same_dialogue_events() {
    async fn run() -> Vec<EventBody> {
        let fx = fixture();
        unlock_warrior(&fx).await;
        act(&fx, talk("class_instructor", "t1")).await.unwrap();
        let (id, _, _) = last_line(&fx).await;
        act(&fx, choose(&id, "ask_offer", "c1")).await.unwrap();
        act(&fx, choose(&id, "pick_warrior", "c2")).await.unwrap();
        events(&fx).await
    }
    assert_eq!(run().await, run().await);
}

#[tokio::test]
async fn the_snapshot_carries_the_open_dialogue_and_drops_it_when_closed() {
    let fx = fixture();
    let open = |fx: &Fixture| {
        let (store, clock) = (fx.store.clone(), fx.clock.clone());
        async move {
            snapshot(&store, clock, Default::default())
                .await
                .unwrap()
                .dialogue
        }
    };
    assert!(open(&fx).await.is_none());
    act(&fx, talk("gate_captain", "t1")).await.unwrap();
    let (id, choices, _) = last_line(&fx).await;
    let view = open(&fx).await.expect("열린 대화");
    assert_eq!(view.dialogue_id, id);
    assert_eq!(view.npc_id.0, "gate_captain");
    assert_eq!(
        view.choices
            .iter()
            .map(|c| c.choice_id.clone())
            .collect::<Vec<_>>(),
        choices
    );
    act(&fx, choose(&id, "about_road", "c1")).await.unwrap();
    assert!(open(&fx).await.unwrap().line.text.contains("순찰"));
    act(&fx, end(&id, "e1")).await.unwrap();
    assert!(open(&fx).await.is_none());
}

// --- AI 대사 (SRV-70) ---

#[tokio::test]
async fn a_late_ai_line_replaces_only_the_wording_of_the_open_line() {
    use living_world_protocol::{LineSource, StagingProposal};

    use crate::world::usecase::staging::apply_in;

    let fx = fixture();
    act(&fx, talk("gate_captain", "t1")).await.unwrap();
    let (id, choices, _) = last_line(&fx).await;
    let seq = fx.store.run(|state| state.events.last_seq()).await.unwrap();
    let version = fx.version().await;
    let proposal = StagingProposal {
        event_seq: seq,
        text: "성문은 내 책임이다. 수상한 낌새만 없다면 말 없이 지나가라.".into(),
    };
    fx.store
        .run(move |state| apply_in(state, &proposal))
        .await
        .unwrap()
        .unwrap();
    let view = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap()
        .dialogue
        .expect("열린 대화");
    assert_eq!(view.line.source, LineSource::Ai);
    assert!(view.line.text.contains("책임"));
    // 선택지·상태 버전은 그대로다: AI 는 말투만 바꾼다.
    assert_eq!(
        view.choices
            .iter()
            .map(|c| c.choice_id.clone())
            .collect::<Vec<_>>(),
        choices
    );
    assert_eq!(fx.version().await, version);
    let recorded = events(&fx).await;
    assert!(matches!(
        recorded.last(),
        Some(EventBody::StagingUpdated { .. })
    ));
    let Some(EventBody::DialogueLine { line, .. }) = recorded
        .iter()
        .rev()
        .find(|body| matches!(body, EventBody::DialogueLine { .. }))
    else {
        panic!("대사 이벤트가 있어야 한다");
    };
    assert_eq!(line.source, LineSource::Ai);
    // 다음 노드의 대사는 다시 템플릿으로 시작한다.
    act(&fx, choose(&id, "about_road", "c1")).await.unwrap();
    let next = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap()
        .dialogue
        .unwrap();
    assert_eq!(next.line.source, LineSource::Template);
}
