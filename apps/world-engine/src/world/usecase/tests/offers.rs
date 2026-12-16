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
