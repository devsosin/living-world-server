//! 가방·장비 행동: 착용·해제·사용·버리기·전리품 수령과 계약 오류 코드, 전투·스냅샷 반영.

use living_world_domain::EntityId;
use living_world_domain::character::Character;
use living_world_domain::ids::{ItemId, MonsterSpeciesId};
use living_world_domain::item::{EquipSlot as DomainSlot, PendingLoot};
use living_world_domain::time::GameTime;
use living_world_protocol::{
    ActionId, ActionRequest, BattleId, BattleSide, Encounter, EquipSlot, ErrorCode, EventBody,
    EventSeq, ItemSource, StateVersion,
};

use super::fixture::{Fixture, fixture, request};
use crate::world::errors::WorldError;
use crate::world::types::WorldState;
use crate::world::usecase::engage::setup::prepare;
use crate::world::usecase::{effective, snapshot};

fn id(raw: &str) -> ItemId {
    ItemId::new(raw)
}

async fn give(fx: &Fixture, items: &'static [(&'static str, u32)]) {
    fx.store
        .run(move |state| {
            for (raw, count) in items {
                let def = state
                    .catalog
                    .items
                    .iter()
                    .find(|def| def.id.0 == *raw)
                    .unwrap()
                    .clone();
                state.character.inventory.try_add(&def, *count).unwrap();
            }
        })
        .await
        .unwrap();
}

async fn act(fx: &Fixture, mut req: ActionRequest) -> Result<(), WorldError> {
    req.expected_state_version = fx.version().await;
    fx.act(req).await
}

fn code(result: Result<(), WorldError>) -> ErrorCode {
    match result {
        Err(WorldError::Rejected(error)) => error.code,
        other => panic!("거절이어야 한다: {other:?}"),
    }
}

fn with(mut req: ActionRequest, slot: Option<EquipSlot>, count: Option<u32>) -> ActionRequest {
    req.slot = slot;
    req.count = count;
    req
}

fn equip_req(item: &str, key: &str) -> ActionRequest {
    request(ActionId::EquipItem, Some(item), 0, key)
}

async fn query<R: Send + 'static>(
    fx: &Fixture,
    read: impl FnOnce(&mut WorldState) -> R + Send + 'static,
) -> R {
    fx.store.run(read).await.unwrap()
}

async fn events(fx: &Fixture) -> Vec<EventBody> {
    query(fx, |state| {
        state
            .events
            .since(EventSeq(0))
            .into_iter()
            .map(|event| event.body)
            .collect()
    })
    .await
}

#[tokio::test]
async fn equipping_moves_the_item_raises_effective_stats_and_emits_equipment_changed() {
    let fx = fixture();
    give(&fx, &[("iron_sword", 1)]).await;
    let before = query(&fx, |s| effective::stats(s)).await;
    act(&fx, equip_req("iron_sword", "e1")).await.unwrap();
    let after = query(&fx, |s| effective::stats(s)).await;
    assert_eq!(after.attack, before.attack + 5);
    let (bag, worn) = query(&fx, |s| {
        (
            s.character.inventory.count(&ItemId::new("iron_sword")),
            s.character.equipment.weapon.clone(),
        )
    })
    .await;
    assert_eq!((bag, worn), (0, Some(id("iron_sword"))));
    assert!(events(&fx).await.iter().any(|body| matches!(
        body,
        EventBody::EquipmentChanged { slot: EquipSlot::Weapon, from: None, to: Some(to) } if *to == id("iron_sword")
    )));
}

#[tokio::test]
async fn equipped_stats_reach_the_battle_participant_and_the_snapshot() {
    let fx = fixture();
    give(&fx, &[("iron_sword", 1), ("leather_armor", 1)]).await;
    let plain = query(&fx, |s| {
        s.encounter = Some(wolf());
        prepare(s).unwrap().setup.participants[0].stats
    })
    .await;
    act(&fx, equip_req("iron_sword", "a")).await.unwrap();
    act(&fx, equip_req("leather_armor", "b")).await.unwrap();
    let geared = query(&fx, |s| {
        s.encounter = Some(wolf());
        s.battle = None;
        prepare(s).unwrap().setup.participants[0].stats
    })
    .await;
    assert_eq!(geared.attack, plain.attack + 5);
    assert_eq!(geared.defense, plain.defense + 2);
    assert_eq!(geared.max_hp, plain.max_hp + 10);
    let snapshot = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(snapshot.character.effective_stats, Some(geared));
    let equipment = snapshot.character.equipment.unwrap();
    assert_eq!(equipment.weapon, Some(id("iron_sword")));
    assert_eq!(equipment.armor, Some(id("leather_armor")));
    assert_eq!(snapshot.character.inventory.capacity, Some(24));
    assert!(
        snapshot
            .catalog
            .unwrap()
            .items
            .iter()
            .any(|d| d.id.0 == "iron_sword")
    );
}

fn wolf() -> Encounter {
    Encounter {
        id: EntityId(1_000_001),
        species: MonsterSpeciesId::new("wolf"),
        name: "늑대".into(),
        tameable: true,
        count: 1,
        depth: 0,
        level: 1,
    }
}

#[tokio::test]
async fn rule_errors_map_to_the_contract_codes() {
    let fx = fixture();
    give(
        &fx,
        &[
            ("chain_mail", 1),
            ("leather_armor", 1),
            ("health_potion", 1),
        ],
    )
    .await;
    // 레벨 4 캐릭터지만 정의에 없는 아이템·가방에 없는 아이템.
    assert_eq!(
        code(act(&fx, equip_req("nope", "1")).await),
        ErrorCode::ItemNotFound
    );
    assert_eq!(
        code(act(&fx, equip_req("worn_sword", "2")).await),
        ErrorCode::ItemNotFound
    );
    let wrong = with(
        equip_req("leather_armor", "3"),
        Some(EquipSlot::Weapon),
        None,
    );
    assert_eq!(code(act(&fx, wrong).await), ErrorCode::SlotMismatch);
    fx.store.run(|s| s.character.level = 1).await.unwrap();
    assert_eq!(
        code(act(&fx, equip_req("chain_mail", "4")).await),
        ErrorCode::LevelTooLow
    );
    assert_eq!(
        code(act(&fx, equip_req("health_potion", "5")).await),
        ErrorCode::InvalidAction
    );
    let nothing = with(
        request(ActionId::UnequipItem, None, 0, "6"),
        Some(EquipSlot::Armor),
        None,
    );
    assert_eq!(code(act(&fx, nothing).await), ErrorCode::InvalidAction);
}

#[tokio::test]
async fn unequipping_into_a_full_bag_is_bag_full_and_changes_nothing() {
    let fx = fixture();
    give(&fx, &[("leather_armor", 1)]).await;
    act(&fx, equip_req("leather_armor", "w")).await.unwrap();
    fx.store
        .run(|s| s.character.inventory.capacity = s.character.inventory.used_slots() as u32)
        .await
        .unwrap();
    let take_off = with(
        request(ActionId::UnequipItem, None, 0, "off"),
        Some(EquipSlot::Armor),
        None,
    );
    assert_eq!(code(act(&fx, take_off).await), ErrorCode::BagFull);
    let worn = query(&fx, |s| s.character.equipment.armor.clone()).await;
    assert_eq!(worn, Some(id("leather_armor")));
}

#[tokio::test]
async fn unequipping_lowers_max_hp_and_clamps_current_hp() {
    let fx = fixture();
    give(&fx, &[("chain_mail", 1)]).await;
    act(&fx, equip_req("chain_mail", "w")).await.unwrap();
    let max = query(&fx, |s| {
        s.character.hp = effective::stats(s).max_hp;
        s.character.hp
    })
    .await;
    let off = with(
        request(ActionId::UnequipItem, None, 0, "off"),
        Some(EquipSlot::Armor),
        None,
    );
    act(&fx, off).await.unwrap();
    let hp = query(&fx, |s| s.character.hp).await;
    assert_eq!(hp, max - 15);
}

#[tokio::test]
async fn using_a_potion_heals_up_to_the_effective_max_and_emits_item_used() {
    let fx = fixture();
    fx.store
        .run(|s| {
            s.character.hp = 50;
            s.vitals_mark = s.vitals_mark.max(GameTime(0));
        })
        .await
        .unwrap();
    act(
        &fx,
        request(ActionId::UseItem, Some("health_potion"), 0, "u1"),
    )
    .await
    .unwrap();
    let (hp, left) = query(&fx, |s| {
        (
            s.character.hp,
            s.character.inventory.count(&ItemId::new("health_potion")),
        )
    })
    .await;
    assert!(hp >= 90, "{hp}");
    assert_eq!(left, 2);
    assert!(events(&fx).await.iter().any(|body| matches!(
        body,
        EventBody::ItemUsed {
            hp: Some(_),
            mp: None,
            food: None,
            ..
        }
    )));
    // 가득 차 있으면 아껴 두도록 거절한다.
    fx.store.run(|s| s.character.hp = 1).await.unwrap();
    let max = query(&fx, |s| effective::stats(s).max_hp).await;
    fx.store.run(move |s| s.character.hp = max).await.unwrap();
    assert_eq!(
        code(
            act(
                &fx,
                request(ActionId::UseItem, Some("health_potion"), 0, "u2")
            )
            .await
        ),
        ErrorCode::InvalidAction
    );
}

#[tokio::test]
async fn discarding_removes_items_and_rejects_more_than_owned() {
    let fx = fixture();
    let two = with(
        request(ActionId::DiscardItem, Some("health_potion"), 0, "d1"),
        None,
        Some(2),
    );
    act(&fx, two).await.unwrap();
    assert_eq!(
        query(&fx, |s| s
            .character
            .inventory
            .count(&ItemId::new("health_potion")))
        .await,
        1
    );
    let too_many = with(
        request(ActionId::DiscardItem, Some("health_potion"), 0, "d2"),
        None,
        Some(5),
    );
    assert_eq!(code(act(&fx, too_many).await), ErrorCode::ItemNotFound);
}

#[tokio::test]
async fn claiming_pending_loot_needs_a_free_slot_and_emits_item_gained_claim() {
    let fx = fixture();
    fx.store
        .run(|s| {
            s.pending_loot.push(PendingLoot {
                item: ItemId::new("bone"),
                count: 4,
                gained_seq: 1,
            });
            s.character.inventory.capacity = s.character.inventory.used_slots() as u32;
        })
        .await
        .unwrap();
    let claim = |key: &str| request(ActionId::ClaimLoot, Some("bone"), 0, key);
    assert_eq!(code(act(&fx, claim("c1")).await), ErrorCode::BagFull);
    fx.store
        .run(|s| s.character.inventory.capacity += 1)
        .await
        .unwrap();
    act(&fx, claim("c2")).await.unwrap();
    assert!(query(&fx, |s| s.pending_loot.is_empty()).await);
    assert!(events(&fx).await.iter().any(|body| matches!(
        body,
        EventBody::ItemGained {
            count: 4,
            source: ItemSource::Claim,
            ..
        }
    )));
    assert_eq!(code(act(&fx, claim("c3")).await), ErrorCode::ItemNotFound);
}

#[tokio::test]
async fn the_same_idempotency_key_replays_without_applying_twice_and_stale_versions_fail() {
    let fx = fixture();
    give(&fx, &[("worn_sword", 1)]).await;
    let mut req = equip_req("worn_sword", "same");
    req.expected_state_version = fx.version().await;
    fx.act(req.clone()).await.unwrap();
    let version = fx.version().await;
    fx.act(req.clone()).await.unwrap();
    assert_eq!(fx.version().await, version);
    let stale = equip_req("worn_sword", "other");
    let mut stale = stale;
    stale.expected_state_version = StateVersion(0);
    assert_eq!(code(fx.act(stale).await), ErrorCode::StaleStateVersion);
}

#[tokio::test]
async fn bag_actions_are_rejected_during_a_battle_and_listed_when_possible() {
    let fx = fixture();
    give(&fx, &[("worn_sword", 1)]).await;
    let snapshot = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    for action in [
        ActionId::EquipItem,
        ActionId::UseItem,
        ActionId::DiscardItem,
    ] {
        assert!(snapshot.available_actions.contains(&action), "{action:?}");
    }
    assert!(!snapshot.available_actions.contains(&ActionId::UnequipItem));
    assert!(!snapshot.available_actions.contains(&ActionId::ClaimLoot));
    fx.store
        .run(|s| s.battle = Some(BattleId(1)))
        .await
        .unwrap();
    assert_eq!(
        code(act(&fx, equip_req("worn_sword", "b")).await),
        ErrorCode::InvalidAction
    );
}

#[tokio::test]
async fn equipment_and_the_bag_survive_a_restart() {
    let fx = fixture();
    give(&fx, &[("iron_sword", 1)]).await;
    act(&fx, equip_req("iron_sword", "p")).await.unwrap();
    let character = query(&fx, |s| s.character.clone()).await;
    let json = serde_json::to_string(&character).unwrap();
    let back: Character = serde_json::from_str(&json).unwrap();
    assert_eq!(back.equipment.weapon, Some(id("iron_sword")));
    assert_eq!(
        back.equipment.get(DomainSlot::Weapon),
        Some(&id("iron_sword"))
    );
}

#[test]
fn swapping_gear_changes_the_battle_result() {
    use super::outcome::{fight, world};
    let dealt = |gear: bool| {
        let mut state = world("orc_scout");
        state.character.hp = state.character.stats.max_hp;
        if gear {
            let sword = ItemId::new("iron_sword");
            state.character.equipment.weapon = Some(sword);
        }
        let report = fight(&mut state, &[]);
        let ticks = report.end.tick;
        let dealt: u32 = report
            .end
            .unit_records
            .iter()
            .filter(|r| r.side == BattleSide::Allied)
            .map(|r| r.damage_dealt)
            .sum();
        (ticks, dealt)
    };
    assert_ne!(dealt(false), dealt(true));
}
