//! NPC 의뢰 (SRV-178): 서버 조건이 `quest_ask` 를 열고, AI 는 템플릿·문구 힌트만 주며, 보상은 서버 표에서만 나온다.

use living_world_domain::ids::NpcId;
use living_world_domain::time::GameTime;
use living_world_protocol::{
    ActionId, ActionRequest, EventBody, EventSeq, LineSource, QuestOfferProposal,
};

use super::fixture::{Fixture, fixture, request};
use crate::world::errors::WorldError;
use crate::world::usecase::quest::{self, QuestReject, Trigger};
use crate::world::usecase::snapshot;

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

async fn events(fx: &Fixture) -> Vec<EventBody> {
    fx.store
        .run(|state| state.events.since(EventSeq(0)))
        .await
        .unwrap()
        .into_iter()
        .map(|event| event.body)
        .collect()
}

/// 가장 최근 대사의 (대화 ID, 문구 출처, 문구, 선택지 ID 들).
async fn last_line(fx: &Fixture) -> (String, LineSource, String, Vec<String>) {
    events(fx)
        .await
        .into_iter()
        .rev()
        .find_map(|body| match body {
            EventBody::DialogueLine {
                dialogue_id,
                line,
                choices,
                ..
            } => Some((
                dialogue_id,
                line.source,
                line.text,
                choices.into_iter().map(|c| c.choice_id).collect(),
            )),
            _ => None,
        })
        .expect("dialogue_line")
}

async fn hint(fx: &Fixture, npc: &str, template: &str, text: &str) -> Result<(), QuestReject> {
    let proposal = QuestOfferProposal {
        npc_id: NpcId::new(npc),
        template_id: template.into(),
        text: text.into(),
    };
    fx.store
        .run(move |state| quest::apply_hint(state, &proposal))
        .await
        .unwrap()
}

async fn quest_count(fx: &Fixture) -> usize {
    snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap()
        .quests
        .len()
}

#[tokio::test]
async fn the_ask_choice_shows_only_for_npcs_with_a_template_and_sits_before_the_exit() {
    let fx = fixture();
    act(&fx, talk("gate_captain", "t1")).await.unwrap();
    let (_, _, _, choices) = last_line(&fx).await;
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
    // 하이델은 창이 열린 동안 아르바이트(훈련장 보조)가 있어 묻는 선택지가 있다. 창이 닫히면(Lv21) 사라진다.
    act(&fx, talk("class_instructor", "t2")).await.unwrap();
    let (_, _, _, choices) = last_line(&fx).await;
    assert!(choices.contains(&"quest_ask".to_owned()));
    fx.store
        .run(|state| {
            state.character.level = 21;
            state.dialogue.active = None;
        })
        .await
        .unwrap();
    act(&fx, talk("class_instructor", "t3")).await.unwrap();
    let (_, _, _, choices) = last_line(&fx).await;
    assert!(!choices.contains(&"quest_ask".to_owned()));
}

#[tokio::test]
async fn asking_without_ai_offers_the_first_template_and_accepting_records_it() {
    let fx = fixture();
    act(&fx, talk("gate_captain", "t1")).await.unwrap();
    let (id, ..) = last_line(&fx).await;
    act(&fx, choose(&id, "quest_ask", "c1")).await.unwrap();
    let (_, source, text, choices) = last_line(&fx).await;
    assert_eq!(source, LineSource::Template);
    assert!(text.contains("30골드"));
    assert_eq!(choices, ["quest_accept", "quest_decline"]);
    let before = fx.version().await;
    act(&fx, choose(&id, "quest_accept", "c2")).await.unwrap();
    assert_eq!(fx.version().await.0, before.0 + 1);
    let view = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(view.quests.len(), 1);
    assert_eq!(view.quests[0].quest_id, "patrol_beasts");
    assert_eq!((view.quests[0].progress, view.quests[0].goal), (0, 3));
    assert!(view.dialogue.is_none(), "수락하면 대화가 끝난다");
    assert!(events(&fx).await.iter().any(|body| matches!(
        body,
        EventBody::QuestAccepted { quest_id, goal: 3, .. } if quest_id == "patrol_beasts"
    )));
    // 이미 한 의뢰가 있으면 더는 제안하지 않는다.
    act(&fx, talk("gate_innkeeper", "t2")).await.unwrap();
    let (_, _, _, choices) = last_line(&fx).await;
    assert!(!choices.contains(&"quest_ask".to_owned()));
}

#[tokio::test]
async fn the_same_accept_twice_is_applied_once() {
    let fx = fixture();
    act(&fx, talk("gate_captain", "t1")).await.unwrap();
    let (id, ..) = last_line(&fx).await;
    act(&fx, choose(&id, "quest_ask", "c1")).await.unwrap();
    act(&fx, choose(&id, "quest_accept", "c2")).await.unwrap();
    act(&fx, choose(&id, "quest_accept", "c3")).await.unwrap();
    assert_eq!(quest_count(&fx).await, 1);
    let accepted = events(&fx)
        .await
        .iter()
        .filter(|body| matches!(body, EventBody::QuestAccepted { .. }))
        .count();
    assert_eq!(accepted, 1);
}

#[tokio::test]
async fn declining_cools_the_npc_down_for_six_game_hours() {
    let fx = fixture();
    act(&fx, talk("gate_captain", "t1")).await.unwrap();
    let (id, ..) = last_line(&fx).await;
    act(&fx, choose(&id, "quest_ask", "c1")).await.unwrap();
    act(&fx, choose(&id, "quest_decline", "c2")).await.unwrap();
    assert_eq!(quest_count(&fx).await, 0);
    act(&fx, talk("gate_captain", "t2")).await.unwrap();
    let (_, _, _, choices) = last_line(&fx).await;
    assert!(!choices.contains(&"quest_ask".to_owned()));
    // 쿨다운이 지나면 다시 보인다.
    fx.store
        .run(|state| {
            state
                .character
                .quests
                .cool_down(&NpcId::new("gate_captain"), GameTime(0));
        })
        .await
        .unwrap();
    act(&fx, talk("gate_captain", "t3")).await.unwrap();
    let (_, _, _, choices) = last_line(&fx).await;
    assert!(choices.contains(&"quest_ask".to_owned()));
}

#[tokio::test]
async fn a_valid_ai_hint_changes_only_the_wording_and_numbers_still_come_from_the_table() {
    let fx = fixture();
    let ai_text = "교역소에 소식을 전해 줄 사람이 필요해요. 다녀오면 20골드를 챙겨 드릴게요.";
    hint(&fx, "gate_innkeeper", "errand_post", ai_text)
        .await
        .unwrap();
    act(&fx, talk("gate_innkeeper", "t1")).await.unwrap();
    let (id, ..) = last_line(&fx).await;
    act(&fx, choose(&id, "quest_ask", "c1")).await.unwrap();
    let (_, source, text, _) = last_line(&fx).await;
    assert_eq!((source, text.as_str()), (LineSource::Ai, ai_text));
    let view = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(view.dialogue.unwrap().line.source, LineSource::Ai);
    act(&fx, choose(&id, "quest_accept", "c2")).await.unwrap();
    let view = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(
        (view.quests[0].quest_id.as_str(), view.quests[0].goal),
        ("errand_post", 1)
    );
}

#[tokio::test]
async fn bad_ai_hints_are_rejected_counted_and_the_template_offer_stands() {
    let fx = fixture();
    assert_eq!(
        hint(
            &fx,
            "gate_innkeeper",
            "errand_post",
            "교역소까지 다녀오면 500골드를 주지."
        )
        .await,
        Err(QuestReject::InvalidText)
    );
    assert_eq!(
        hint(&fx, "gate_innkeeper", "patrol_beasts", "3번 이기면 30골드.").await,
        Err(QuestReject::NotAGiver)
    );
    assert_eq!(
        hint(&fx, "gate_innkeeper", "free_gold", "공짜 골드").await,
        Err(QuestReject::UnknownTemplate)
    );
    assert_eq!(
        hint(&fx, "nobody", "errand_post", "20골드").await,
        Err(QuestReject::UnknownNpc)
    );
    act(&fx, talk("gate_innkeeper", "t1")).await.unwrap();
    let (id, ..) = last_line(&fx).await;
    act(&fx, choose(&id, "quest_ask", "c1")).await.unwrap();
    let (_, source, text, _) = last_line(&fx).await;
    assert_eq!(source, LineSource::Template);
    assert!(text.contains("20골드"));
}

#[tokio::test]
async fn progress_completion_and_the_gold_reward_follow_the_table() {
    let fx = fixture();
    act(&fx, talk("gate_captain", "t1")).await.unwrap();
    let (id, ..) = last_line(&fx).await;
    act(&fx, choose(&id, "quest_ask", "c1")).await.unwrap();
    act(&fx, choose(&id, "quest_accept", "c2")).await.unwrap();
    let gold = fx.store.run(|state| state.character.gold).await.unwrap();
    for _ in 0..3 {
        fx.store
            .run(|state| quest::observe(state, Some(Trigger::BattleWon)))
            .await
            .unwrap();
    }
    let after = fx.store.run(|state| state.character.gold).await.unwrap();
    assert_eq!(after, gold + 30);
    let recorded = events(&fx).await;
    let progressed = recorded
        .iter()
        .filter(|body| matches!(body, EventBody::QuestProgressed { .. }))
        .count();
    assert_eq!(progressed, 2, "마지막 한 칸은 완료 이벤트로 온다");
    assert!(recorded.iter().any(|body| matches!(
        body,
        EventBody::QuestCompleted {
            reward_gold: 30,
            ..
        }
    )));
    assert_eq!(quest_count(&fx).await, 0);
    // 끝낸 템플릿은 다시 제안하지 않는다 (레벨이 되면 다른 템플릿만 나온다).
    act(&fx, talk("gate_captain", "t2")).await.unwrap();
    let (id, _, _, choices) = last_line(&fx).await;
    if choices.contains(&"quest_ask".to_owned()) {
        act(&fx, choose(&id, "quest_ask", "c3")).await.unwrap();
        let (_, _, text, _) = last_line(&fx).await;
        assert!(!text.contains("30골드"));
    }
}

#[tokio::test]
async fn only_matching_events_move_the_quest_and_unrelated_ones_do_not() {
    use living_world_domain::ids::LocationId;
    let fx = fixture();
    fx.store
        .run(|state| {
            state
                .character
                .quests
                .accept("errand_post", &NpcId::new("gate_innkeeper"), 1);
        })
        .await
        .unwrap();
    // 다른 장소 도착이나 던전 정복은 세지 않는다.
    for trigger in [
        Trigger::BattleWon,
        Trigger::DungeonCleared("abandoned_mine".to_owned()),
        Trigger::Arrived("gate".into()),
    ] {
        fx.store
            .run(move |state| quest::observe(state, Some(trigger)))
            .await
            .unwrap();
    }
    assert_eq!(quest_count(&fx).await, 1);
    let body = EventBody::MoveCompleted {
        location: Some(LocationId::new("merchant_post")),
        point: None,
    };
    assert_eq!(
        quest::trigger(&body),
        Some(Trigger::Arrived("merchant_post".into()))
    );
    fx.store
        .run(move |state| state.append_event("도착했다.".into(), body))
        .await
        .unwrap();
    assert_eq!(quest_count(&fx).await, 0);
}
