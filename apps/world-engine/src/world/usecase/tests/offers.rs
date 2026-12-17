//! 직업 제안 (SRV-173): 이벤트가 확정될 때 요건을 다시 평가해 제안을 알리고, 시간으로는 사라지지 않으며,
//! 다른 직업으로 바뀌어 요건을 잃을 때만 철회한다. 재시작 뒤에도 같은 목록이고 다시 알리지 않는다.

use living_world_domain::character::WeaponProficiency;
use living_world_domain::ids::SkillId;
use living_world_domain::item::WeaponType;
use living_world_protocol::{
    ActionId, CharacterJob, ClassOffer, ClassOfferSource, EventBody, EventSeq,
};

use super::fixture::{Fixture, fixture, request};
use crate::world::types::WorldState;
use crate::world::usecase::snapshot;

/// 스킬을 발견했다는 이벤트까지 확정한다 (실제 길과 같다: 상태 변경 뒤 이벤트).
fn discover(state: &mut WorldState, skill: &str) {
    state.character.discover_skill(SkillId::new(skill));
    state.append_event(
        "스킬을 얻었다.".to_owned(),
        EventBody::SkillDiscovered {
            skill: SkillId::new(skill),
        },
    );
}

async fn unlock_warrior(fx: &Fixture) {
    fx.store
        .run(|state| {
            state.character.weapon_proficiency.push(WeaponProficiency {
                weapon_type: WeaponType::Sword,
                counter: 30,
            });
            discover(state, "power_strike");
        })
        .await
        .unwrap();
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

async fn offers(fx: &Fixture) -> Vec<ClassOffer> {
    snapshot(&fx.store, fx.clock.clone())
        .await
        .unwrap()
        .class_offers
}

fn available(body: &EventBody) -> Option<(&str, ClassOfferSource, &str)> {
    match body {
        EventBody::ClassOfferAvailable {
            offer_id,
            source,
            text,
            ..
        } => Some((offer_id, *source, text)),
        _ => None,
    }
}

#[tokio::test]
async fn a_new_character_has_no_offers() {
    let fx = fixture();
    assert!(offers(&fx).await.is_empty());
    assert!(
        !events(&fx)
            .await
            .iter()
            .any(|body| available(body).is_some())
    );
}

#[tokio::test]
async fn meeting_the_requirements_announces_an_instructor_offer_once() {
    let fx = fixture();
    unlock_warrior(&fx).await;
    let held = offers(&fx).await;
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].offer_id, "offer_npc_warrior");
    assert_eq!(held[0].class_id, CharacterJob::Warrior);
    assert_eq!(held[0].source, ClassOfferSource::Npc);
    assert_eq!(held[0].from_npc_id.as_ref().unwrap().0, "class_instructor");
    let log = events(&fx).await;
    let notices: Vec<_> = log.iter().filter_map(available).collect();
    assert_eq!(notices.len(), 1);
    assert!(notices[0].2.contains("교관 하이델"), "{}", notices[0].2);
    // 다른 이벤트가 이어져도 같은 제안을 다시 알리지 않는다.
    fx.store
        .run(|state| discover(state, "scouting"))
        .await
        .unwrap();
    let log = events(&fx).await;
    assert_eq!(log.iter().filter_map(available).count(), 1);
}

#[tokio::test]
async fn an_offer_makes_the_class_action_available_and_choose_class_accepts_its_class_id() {
    let fx = fixture();
    unlock_warrior(&fx).await;
    let snap = snapshot(&fx.store, fx.clock.clone()).await.unwrap();
    assert!(snap.available_actions.contains(&ActionId::ChooseClass));
    let version = fx.version().await.0;
    fx.act(request(
        ActionId::ChooseClass,
        Some("warrior"),
        version,
        "pick",
    ))
    .await
    .unwrap();
    assert_eq!(
        snapshot(&fx.store, fx.clock.clone())
            .await
            .unwrap()
            .character
            .job,
        CharacterJob::Warrior
    );
}

#[tokio::test]
async fn an_offer_does_not_expire_with_time() {
    let fx = fixture();
    unlock_warrior(&fx).await;
    let before = offers(&fx).await;
    // 게임 시간으로 며칠이 지난다 (6배속, 실제 20시간 = 게임 5일).
    fx.time.advance_seconds(20 * 3600);
    fx.settle().await;
    assert_eq!(offers(&fx).await, before);
    assert!(
        !events(&fx)
            .await
            .iter()
            .any(|body| matches!(body, EventBody::ClassOfferWithdrawn { .. }))
    );
}

#[tokio::test]
async fn changing_class_withdraws_only_the_offers_that_no_longer_apply_and_opens_the_advance() {
    let fx = fixture();
    unlock_warrior(&fx).await;
    fx.store
        .run(|state| {
            state.character.weapon_proficiency.push(WeaponProficiency {
                weapon_type: WeaponType::Bow,
                counter: 30,
            });
            discover(state, "aimed_shot");
        })
        .await
        .unwrap();
    assert_eq!(offers(&fx).await.len(), 2);
    let version = fx.version().await.0;
    fx.act(request(
        ActionId::ChooseClass,
        Some("warrior"),
        version,
        "p",
    ))
    .await
    .unwrap();
    // 기본 직업을 골랐으니 기본 직업 제안(전사·사수)은 모두 빠진다.
    assert!(offers(&fx).await.is_empty());
    let withdrawn: Vec<_> = events(&fx)
        .await
        .into_iter()
        .filter_map(|body| match body {
            EventBody::ClassOfferWithdrawn { offer_id } => Some(offer_id),
            _ => None,
        })
        .collect();
    assert_eq!(withdrawn, ["offer_npc_warrior", "offer_npc_ranger"]);
    // 전직 요건을 채우면 자각 알림("전직이 가능합니다")이 온다.
    fx.store
        .run(|state| discover(state, "trade_sense"))
        .await
        .unwrap();
    let held = offers(&fx).await;
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].offer_id, "offer_realization_merchant");
    assert_eq!(held[0].source, ClassOfferSource::Realization);
    assert_eq!(held[0].from_npc_id, None);
    let log = events(&fx).await;
    let last = log.iter().filter_map(available).next_back().unwrap();
    assert!(last.2.contains("전직이 가능합니다"), "{}", last.2);
    // 전직하면 그 제안도 사라진다.
    let version = fx.version().await.0;
    fx.act(request(
        ActionId::AdvanceClass,
        Some("merchant"),
        version,
        "adv",
    ))
    .await
    .unwrap();
    assert!(offers(&fx).await.is_empty());
}

// --- 이벤트 직업 (SRV-174) ---

use living_world_protocol::ErrorCode;

use crate::world::errors::WorldError;

fn talk(npc: &str, key: &str) -> living_world_protocol::ActionRequest {
    request(ActionId::TalkNpc, Some(npc), 0, key)
}

fn choose(dialogue: &str, choice: &str, key: &str) -> living_world_protocol::ActionRequest {
    let mut req = request(ActionId::DialogueChoose, Some(dialogue), 0, key);
    req.choice_id = Some(choice.into());
    req
}

async fn act(
    fx: &Fixture,
    mut req: living_world_protocol::ActionRequest,
) -> Result<(), WorldError> {
    req.expected_state_version = fx.version().await;
    fx.act(req).await
}

async fn open_dialogue_id(fx: &Fixture) -> String {
    events(fx)
        .await
        .into_iter()
        .rev()
        .find_map(|body| match body {
            EventBody::DialogueLine { dialogue_id, .. } => Some(dialogue_id),
            _ => None,
        })
        .unwrap()
}

/// 경비 대장의 순찰 이벤트를 대화로 끝낸다.
async fn finish_patrol(fx: &Fixture, key: &str) {
    act(fx, talk("gate_captain", &format!("{key}-t")))
        .await
        .unwrap();
    let id = open_dialogue_id(fx).await;
    act(fx, choose(&id, "about_patrol", &format!("{key}-a")))
        .await
        .unwrap();
    act(fx, choose(&id, "accept_patrol", &format!("{key}-b")))
        .await
        .unwrap();
}

/// 기본 직업(전사)을 고른 캐릭터.
async fn warrior(fx: &Fixture) {
    unlock_warrior(fx).await;
    let version = fx.version().await.0;
    fx.act(request(
        ActionId::ChooseClass,
        Some("warrior"),
        version,
        "w",
    ))
    .await
    .unwrap();
}

#[tokio::test]
async fn the_event_job_is_offered_only_after_the_npc_event_and_a_basic_class() {
    let fx = fixture();
    warrior(&fx).await;
    // 이벤트 전에는 제안도 후보도 없다.
    assert!(offers(&fx).await.is_empty());
    let version = fx.version().await.0;
    let early = fx
        .act(request(
            ActionId::AdvanceClass,
            Some("sentinel"),
            version,
            "early",
        ))
        .await;
    match early {
        Err(WorldError::Rejected(error)) => {
            assert_eq!(error.code, ErrorCode::ClassRequirementNotMet)
        }
        other => panic!("거절이어야 한다: {other:?}"),
    }
    finish_patrol(&fx, "p").await;
    let log = events(&fx).await;
    assert!(log.iter().any(|body| matches!(
        body,
        EventBody::NpcEventCompleted { event_id, npc_id } if event_id == "gate_patrol" && npc_id.0 == "gate_captain"
    )));
    let held = offers(&fx).await;
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].offer_id, "offer_event_sentinel");
    assert_eq!(held[0].class_id, CharacterJob::Sentinel);
    assert_eq!(held[0].source, ClassOfferSource::Event);
    assert_eq!(held[0].from_npc_id.as_ref().unwrap().0, "gate_captain");
    let notice = log.iter().filter_map(available).next_back().unwrap();
    assert!(notice.2.contains("전직이 가능합니다"), "{}", notice.2);
    // 전직한다: 직업이 바뀌고 제안은 철회되며, 곡선은 고른 기본 직업을 이어받는다.
    let before = snapshot(&fx.store, fx.clock.clone())
        .await
        .unwrap()
        .character;
    let version = fx.version().await.0;
    fx.act(request(
        ActionId::AdvanceClass,
        Some("sentinel"),
        version,
        "adv",
    ))
    .await
    .unwrap();
    let snap = snapshot(&fx.store, fx.clock.clone()).await.unwrap();
    assert_eq!(snap.character.job, CharacterJob::Sentinel);
    assert_eq!(snap.character.stats, before.stats);
    assert!(snap.class_offers.is_empty());
}

#[tokio::test]
async fn an_event_can_be_completed_only_once() {
    let fx = fixture();
    finish_patrol(&fx, "p").await;
    let count = |log: &[EventBody]| {
        log.iter()
            .filter(|body| matches!(body, EventBody::NpcEventCompleted { .. }))
            .count()
    };
    assert_eq!(count(&events(&fx).await), 1);
    // 같은 NPC 에게 다시 가도 수락 선택지가 보이지 않아 다시 끝낼 수 없다.
    act(&fx, talk("gate_captain", "again")).await.unwrap();
    let id = open_dialogue_id(&fx).await;
    act(&fx, choose(&id, "about_patrol", "again-a"))
        .await
        .unwrap();
    assert!(matches!(
        act(&fx, choose(&id, "accept_patrol", "again-b")).await,
        Err(WorldError::Rejected(error)) if error.code == ErrorCode::InvalidAction
    ));
    assert_eq!(count(&events(&fx).await), 1);
}

#[tokio::test]
async fn an_adventurer_receives_the_event_job_directly() {
    // 이벤트 직업은 자기 요건만 본다: 기본 직업 없이 순찰만 끝내면 바로 제안이 열리고 전직할 수 있다.
    let fx = fixture();
    assert!(offers(&fx).await.is_empty());
    finish_patrol(&fx, "p").await;
    let ids: Vec<_> = offers(&fx)
        .await
        .into_iter()
        .map(|offer| offer.offer_id)
        .collect();
    assert_eq!(ids, ["offer_event_sentinel"]);
    // 기본 직업을 고르면 같은 제안이 유지되고 (철회·재알림 없음) 철회 이벤트도 없다.
    unlock_warrior(&fx).await;
    let version = fx.version().await.0;
    fx.act(request(
        ActionId::ChooseClass,
        Some("warrior"),
        version,
        "w",
    ))
    .await
    .unwrap();
    let ids: Vec<_> = offers(&fx)
        .await
        .into_iter()
        .map(|offer| offer.offer_id)
        .collect();
    assert_eq!(ids, ["offer_event_sentinel"]);
}

#[tokio::test]
async fn the_event_job_can_be_taken_straight_from_adventurer() {
    let fx = fixture();
    finish_patrol(&fx, "p").await;
    let version = fx.version().await.0;
    fx.act(request(
        ActionId::AdvanceClass,
        Some("sentinel"),
        version,
        "adv",
    ))
    .await
    .unwrap();
    let snap = snapshot(&fx.store, fx.clock.clone()).await.unwrap();
    assert_eq!(snap.character.job, CharacterJob::Sentinel);
    assert!(snap.class_offers.is_empty());
}

#[tokio::test]
async fn unmet_classes_show_as_locked_question_marks_and_open_when_the_requirement_is_met() {
    let fx = fixture();
    let before = snapshot(&fx.store, fx.clock.clone()).await.unwrap();
    assert!(before.class_offers.is_empty());
    assert!(!before.locked_class_offers.is_empty());
    assert!(
        before
            .locked_class_offers
            .iter()
            .all(|locked| { locked.name == "???" && locked.offer_id.starts_with("locked_") })
    );
    // 이름·직업 ID 는 JSON 어디에도 없다.
    let text = serde_json::to_string(&before.locked_class_offers).unwrap();
    assert!(!text.contains("warrior") && !text.contains("class_id"));
    unlock_warrior(&fx).await;
    let after = snapshot(&fx.store, fx.clock.clone()).await.unwrap();
    assert_eq!(after.class_offers.len(), 1);
    assert_eq!(
        after.locked_class_offers.len(),
        before.locked_class_offers.len() - 1
    );
}
