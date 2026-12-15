use living_world_domain::character::{Character, Job};
use living_world_domain::ids::{ItemId, SkillId};
use living_world_domain::item::{Item, Shop};
use living_world_domain::world::static_world;

use super::*;
use crate::tests::character_at;

fn world() -> (Vec<Item>, Shop) {
    let world = static_world().unwrap();
    let shop = world
        .shops
        .iter()
        .find(|shop| shop.id == "gate_shop")
        .unwrap()
        .clone();
    (world.items, shop)
}

fn id(raw: &str) -> ItemId {
    ItemId::new(raw)
}

fn hero(gold: u32) -> Character {
    let mut hero = character_at("gate");
    hero.gold = gold;
    hero
}

fn with(hero: &Character, items: &[Item], raw: &str, count: u32) -> Character {
    let mut next = hero.clone();
    let def = items.iter().find(|i| i.id.0 == raw).unwrap();
    next.inventory.try_add(def, count).unwrap();
    next
}

fn merchant(mastery_steps: u32) -> Character {
    let mut hero = hero(0);
    hero.job = Job::Merchant;
    hero.class_base = Some(Job::Adventurer);
    hero.discover_skill(SkillId::new("haggling"));
    // 숙련 단계는 카운터에서 계산한다: 큰 값을 넣어 최고 단계까지 올린다.
    if mastery_steps > 1 {
        hero.skill_progress[0].counter = 10_000;
    }
    hero
}

#[test]
fn buying_pays_the_price_and_fills_the_bag() {
    let (items, shop) = world();
    let done = buy(&hero(100), &items, &shop, &id("health_potion"), 2).unwrap();
    assert_eq!(done.gold_change, -60);
    assert_eq!(done.character.gold, 40);
    assert_eq!(done.character.inventory.count(&id("health_potion")), 2);
}

#[test]
fn buying_without_gold_or_room_changes_nothing() {
    let (items, shop) = world();
    let poor = hero(59);
    assert!(matches!(
        buy(&poor, &items, &shop, &id("health_potion"), 2),
        Err(TradeError::NotEnoughGold {
            needed: 60,
            have: 59
        })
    ));
    let mut full = hero(10_000);
    full.inventory.capacity = 1;
    let full = with(&full, &items, "bone", 1);
    assert_eq!(
        buy(&full, &items, &shop, &id("health_potion"), 1),
        Err(TradeError::BagFull)
    );
    assert_eq!(
        buy(&hero(100), &items, &shop, &id("bone"), 1),
        Err(TradeError::NotInStock(id("bone")))
    );
    assert_eq!(
        buy(&hero(100), &items, &shop, &id("health_potion"), 0),
        Err(TradeError::ZeroCount)
    );
}

#[test]
fn selling_pays_forty_percent_floored_once() {
    let (items, _) = world();
    let bag = with(&hero(0), &items, "orc_fang", 3); // 12 × 3 × 40% = 14.4 → 14
    let done = sell(&bag, &items, &id("orc_fang"), 3, 40).unwrap();
    assert_eq!((done.gold_change, done.character.gold), (14, 14));
    assert_eq!(done.character.inventory.count(&id("orc_fang")), 0);
    assert_eq!(
        sell(&bag, &items, &id("orc_fang"), 4, 40),
        Err(TradeError::NotInBag(id("orc_fang")))
    );
}

#[test]
fn a_worn_item_cannot_be_sold() {
    let (items, _) = world();
    let mut worn = hero(0);
    worn.equipment.weapon = Some(id("worn_sword"));
    assert_eq!(
        sell(&worn, &items, &id("worn_sword"), 1, 40),
        Err(TradeError::Equipped(id("worn_sword")))
    );
}

#[test]
fn bulk_sale_takes_every_material_and_nothing_else() {
    let (items, _) = world();
    let bag = with(&hero(0), &items, "bone", 4); // 5 × 4 × 40% = 8
    let bag = with(&bag, &items, "spider_silk", 1); // 25 × 40% = 10
    let bag = with(&bag, &items, "health_potion", 2);
    let done = sell_bulk(&bag, &items, 40).unwrap();
    assert_eq!(done.gold_change, 18);
    assert_eq!(done.character.inventory.stacks.len(), 1);
    assert_eq!(done.character.inventory.count(&id("health_potion")), 2);
    assert_eq!(
        sell_bulk(&done.character, &items, 40),
        Err(TradeError::NothingToSell)
    );
}

#[test]
fn only_a_merchants_haggling_raises_the_rate_up_to_fifty() {
    assert_eq!(sell_percent(&hero(0)), 40);
    assert_eq!(sell_percent(&merchant(1)), 42);
    assert_eq!(sell_percent(&merchant(5)), 50);
    // 상인이 아니면 숙련이 있어도 기본 비율이다.
    let mut adventurer = merchant(5);
    adventurer.job = Job::Adventurer;
    assert_eq!(sell_percent(&adventurer), 40);
}

#[test]
fn trading_back_and_forth_never_gains_gold() {
    let (items, shop) = world();
    let percent = 50;
    for entry in &shop.stock {
        let start = hero(10_000);
        let bought = buy(&start, &items, &shop, &entry.item, 1).unwrap();
        let sold = sell(&bought.character, &items, &entry.item, 1, percent).unwrap();
        assert!(sold.character.gold <= start.gold, "{}", entry.item.0);
    }
}

#[test]
fn selling_past_the_gold_ceiling_is_rejected() {
    let (items, _) = world();
    let bag = with(&hero(u32::MAX), &items, "bone", 1);
    assert_eq!(
        sell(&bag, &items, &id("bone"), 1, 40),
        Err(TradeError::GoldOverflow)
    );
}
