use living_world_domain::character::{
    Character, ClassDef, ClassKind, ClassRequirement, Job, MASTERY_THRESHOLDS, WeaponProficiency,
};
use living_world_domain::ids::{ItemId, SkillId};
use living_world_domain::item::{Item, WeaponType};
use living_world_domain::world::static_world;

use super::*;
use crate::class::options::met;

fn classes() -> Vec<ClassDef> {
    static_world().unwrap().classes
}

fn catalog() -> Vec<Item> {
    static_world().unwrap().items
}

fn hero() -> Character {
    let mut hero = static_world().unwrap().character;
    hero.skills.clear();
    hero.skill_progress.clear();
    hero.allocated = Default::default();
    hero
}

fn trained(mut hero: Character, weapon: WeaponType, level: u32) -> Character {
    let counter = match level {
        1 => 0,
        n => MASTERY_THRESHOLDS[(n - 2) as usize],
    };
    hero.weapon_proficiency.push(WeaponProficiency {
        weapon_type: weapon,
        counter,
    });
    hero
}

fn knows(mut hero: Character, skill: &str) -> Character {
    hero.discover_skill(SkillId::new(skill));
    hero
}

#[test]
fn a_new_adventurer_has_no_class_options() {
    assert!(basic_options(&classes(), &hero()).is_empty());
}

#[test]
fn weapon_proficiency_and_the_related_skill_unlock_a_class_but_either_alone_does_not() {
    let proficient = trained(hero(), WeaponType::Sword, 3);
    assert!(basic_options(&classes(), &proficient).is_empty());
    let skilled = knows(hero(), "power_strike");
    assert!(basic_options(&classes(), &skilled).is_empty());
    let both = knows(proficient, "power_strike");
    assert_eq!(basic_options(&classes(), &both), vec![Job::Warrior]);
    // 숙련 2단계로는 부족하다.
    let low = knows(trained(hero(), WeaponType::Sword, 2), "power_strike");
    assert!(basic_options(&classes(), &low).is_empty());
}

#[test]
fn several_classes_can_open_at_once_and_only_one_is_chosen() {
    let both = knows(
        knows(
            trained(trained(hero(), WeaponType::Sword, 3), WeaponType::Bow, 3),
            "power_strike",
        ),
        "aimed_shot",
    );
    assert_eq!(
        basic_options(&classes(), &both),
        vec![Job::Warrior, Job::Ranger]
    );
    let chosen = choose_class(&classes(), &both, Job::Ranger).unwrap();
    assert_eq!((chosen.from, chosen.to), (Job::Adventurer, Job::Ranger));
    assert_eq!(
        choose_class(&classes(), &chosen.character, Job::Warrior),
        Err(ClassError::AlreadyChosen)
    );
}

#[test]
fn an_unmet_class_is_rejected_without_revealing_requirements() {
    let hero = hero();
    assert_eq!(
        choose_class(&classes(), &hero, Job::Mage),
        Err(ClassError::RequirementNotMet)
    );
    assert_eq!(
        choose_class(&classes(), &hero, Job::Merchant),
        Err(ClassError::RequirementNotMet)
    );
}

#[test]
fn choosing_a_class_switches_the_curve_and_keeps_level_and_exp() {
    let ready = knows(trained(hero(), WeaponType::Staff, 3), "fireball");
    let change = choose_class(&classes(), &ready, Job::Mage).unwrap();
    let after = change.character;
    assert_eq!((after.level, after.exp), (ready.level, ready.exp));
    assert_eq!(after.stats, Job::Mage.stats_at(after.level));
    assert_ne!(after.stats, ready.stats);
}

#[test]
fn merchant_advances_from_any_basic_class_keeps_its_curve_and_grants_haggling() {
    let ready = knows(trained(hero(), WeaponType::Staff, 3), "fireball");
    let mage = choose_class(&classes(), &ready, Job::Mage)
        .unwrap()
        .character;
    assert!(advance_options(&classes(), &mage).is_empty());
    let trader = knows(mage, "trade_sense");
    assert_eq!(advance_options(&classes(), &trader), vec![Job::Merchant]);
    let change = advance_class(&classes(), &trader, Job::Merchant).unwrap();
    assert_eq!((change.from, change.to), (Job::Mage, Job::Merchant));
    assert_eq!(change.granted, Some(SkillId::new("haggling")));
    assert!(change.character.has_skill(&SkillId::new("haggling")));
    assert_eq!(
        change.character.stats,
        Job::Mage.stats_at(change.character.level)
    );
    assert_eq!(
        change
            .character
            .effective_stats(&catalog(), Default::default()),
        Job::Mage.stats_at(change.character.level)
    );
    // 이미 상인이면 더 갈 곳이 없다.
    assert!(advance_options(&classes(), &change.character).is_empty());
    assert_eq!(
        advance_class(&classes(), &change.character, Job::Merchant),
        Err(ClassError::RequirementNotMet)
    );
}

#[test]
fn advancing_before_choosing_a_basic_class_is_rejected() {
    let trader = knows(hero(), "trade_sense");
    assert_eq!(
        advance_class(&classes(), &trader, Job::Merchant),
        Err(ClassError::NoBaseClass)
    );
}

#[test]
fn starting_weapons_are_the_four_family_weapons() {
    let list = starting_weapons(&catalog());
    assert_eq!(list.len(), 4);
    let families: Vec<_> = list.iter().map(|(_, family)| *family).collect();
    assert_eq!(
        families,
        vec![
            WeaponType::Sword,
            WeaponType::Staff,
            WeaponType::Dagger,
            WeaponType::Bow
        ]
    );
}

#[test]
fn choosing_a_starting_weapon_equips_it_starts_proficiency_and_keeps_the_job() {
    let items = catalog();
    let next = choose_starting_weapon(&hero(), &items, &ItemId::new("hunting_bow")).unwrap();
    assert_eq!(next.equipment.weapon, Some(ItemId::new("hunting_bow")));
    assert_eq!(next.job, Job::Adventurer);
    assert!(next.starting_weapon_chosen);
    assert_eq!(next.weapon_proficiency[0].weapon_type, WeaponType::Bow);
    assert_eq!(next.weapon_proficiency[0].level(), 1);
}

#[test]
fn a_second_choice_and_non_starting_weapons_are_rejected() {
    let items = catalog();
    let next = choose_starting_weapon(&hero(), &items, &ItemId::new("worn_sword")).unwrap();
    assert_eq!(
        choose_starting_weapon(&next, &items, &ItemId::new("dagger")),
        Err(StartingWeaponError::AlreadyChosen)
    );
    assert_eq!(
        choose_starting_weapon(&hero(), &items, &ItemId::new("iron_sword")),
        Err(StartingWeaponError::NotAStartingWeapon)
    );
}

#[test]
fn a_worn_weapon_goes_back_to_the_bag_and_a_full_bag_blocks_the_choice() {
    let items = catalog();
    let mut hero = hero();
    hero.equipment.weapon = Some(ItemId::new("iron_sword"));
    let next = choose_starting_weapon(&hero, &items, &ItemId::new("dagger")).unwrap();
    assert_eq!(next.inventory.count(&ItemId::new("iron_sword")), 1);
    hero.inventory.capacity = u32::try_from(hero.inventory.used_slots()).unwrap();
    assert_eq!(
        choose_starting_weapon(&hero, &items, &ItemId::new("dagger")),
        Err(StartingWeaponError::BagFull)
    );
}

// --- 직업 제안 (SRV-173) ---

#[test]
fn offers_are_the_options_in_definition_order_and_carry_their_kind() {
    let hero = knows(
        knows(trained(hero(), WeaponType::Sword, 3), "power_strike"),
        "trade_sense",
    );
    let offers = open_offers(&classes(), &hero);
    // 모험가에게는 기본 직업만 후보이고, 전직은 기본 직업을 고른 뒤에 열린다.
    assert_eq!(
        offers,
        vec![OpenOffer {
            job: Job::Warrior,
            kind: ClassKind::Basic
        }]
    );
}

#[test]
fn an_offer_has_no_time_limit_and_only_goes_away_when_the_requirement_is_lost_by_a_job_change() {
    let hero = knows(
        knows(trained(hero(), WeaponType::Sword, 3), "power_strike"),
        "trade_sense",
    );
    let chosen = choose_class(&classes(), &hero, Job::Warrior)
        .unwrap()
        .character;
    // 기본 직업을 고르면 다른 기본 직업 제안은 사라지고 전직 제안이 열린다.
    let offers = open_offers(&classes(), &chosen);
    assert_eq!(
        offers,
        vec![OpenOffer {
            job: Job::Merchant,
            kind: ClassKind::Advanced
        }]
    );
    // 같은 캐릭터를 몇 번 다시 평가해도 같다 (시계를 읽지 않는다).
    assert_eq!(open_offers(&classes(), &chosen), offers);
    // 전직하면 그 제안도 사라진다.
    let merchant = advance_class(&classes(), &chosen, Job::Merchant)
        .unwrap()
        .character;
    assert!(open_offers(&classes(), &merchant).is_empty());
}

#[test]
fn an_event_requirement_is_met_only_after_that_event_is_completed() {
    let mut classes = classes();
    let sentinel = classes
        .iter_mut()
        .find(|def| def.id == Job::Sentinel)
        .unwrap();
    assert!(matches!(
        sentinel.requirements[0],
        ClassRequirement::EventCompleted { .. }
    ));
    let base = choose_class(
        &classes,
        &knows(trained(hero(), WeaponType::Sword, 3), "power_strike"),
        Job::Warrior,
    )
    .unwrap()
    .character;
    assert!(
        !open_offers(&classes, &base)
            .iter()
            .any(|offer| offer.job == Job::Sentinel)
    );
    assert_eq!(
        advance_class(&classes, &base, Job::Sentinel).unwrap_err(),
        ClassError::RequirementNotMet
    );
    let mut done = base;
    assert!(done.complete_event("gate_patrol"));
    assert!(!done.complete_event("gate_patrol"));
    let change = advance_class(&classes, &done, Job::Sentinel).unwrap();
    assert_eq!(change.to, Job::Sentinel);
    // 부모(전사) 곡선을 이어받는다.
    assert_eq!(change.character.stats, done.base_stats(done.level));
    assert!(
        open_offers(&classes, &change.character)
            .iter()
            .all(|offer| offer.job != Job::Sentinel)
    );
}

#[test]
fn an_adventurer_receives_an_event_job_directly_once_the_event_is_done() {
    let classes = classes();
    let mut hero = hero();
    // 이벤트 전에는 후보도 거절 사유도 요건 미충족이다 (이벤트 직업은 기본 직업 없이도 요건만 본다).
    assert!(advance_options(&classes, &hero).is_empty());
    assert_eq!(
        advance_class(&classes, &hero, Job::Sentinel),
        Err(ClassError::RequirementNotMet)
    );
    assert!(hero.complete_event("gate_patrol"));
    assert_eq!(advance_options(&classes, &hero), vec![Job::Sentinel]);
    assert_eq!(
        open_offers(&classes, &hero),
        vec![OpenOffer {
            job: Job::Sentinel,
            kind: ClassKind::Advanced
        }]
    );
    // 이벤트 직업이 아닌 전직은 여전히 기본 직업이 먼저다.
    let trader = knows(hero.clone(), "trade_sense");
    assert_eq!(
        advance_class(&classes, &trader, Job::Merchant),
        Err(ClassError::NoBaseClass)
    );
    let change = advance_class(&classes, &hero, Job::Sentinel).unwrap();
    assert_eq!((change.from, change.to), (Job::Adventurer, Job::Sentinel));
    assert_eq!(change.character.job, Job::Sentinel);
    assert!(open_offers(&classes, &change.character).is_empty());
}

fn with_requirements(requirements: Vec<ClassRequirement>) -> ClassDef {
    let mut def = classes()
        .into_iter()
        .find(|def| def.id == Job::Warrior)
        .unwrap();
    def.requirements = requirements;
    def
}

#[test]
fn a_base_stat_requirement_counts_trained_points_but_not_gear() {
    use living_world_domain::stats::StatId;
    let mut hero = hero();
    let strength = hero.stat_totals(hero.level).strength;
    let def = with_requirements(vec![ClassRequirement::StatBaseAtLeast {
        stat: StatId::Str,
        min: strength + 2,
    }]);
    assert!(!met(&hero, &def));
    hero.trained.strength += 1;
    assert!(!met(&hero, &def));
    hero.allocated.strength += 1;
    assert!(met(&hero, &def));
}

#[test]
fn a_passive_requirement_follows_the_tier_and_unknown_ids_never_pass() {
    let mut hero = hero();
    let walking = |level| {
        with_requirements(vec![ClassRequirement::PassiveAtLeast {
            passive: "walking".to_owned(),
            level,
        }])
    };
    assert!(!met(&hero, &walking(2)));
    hero.passives.walking_seconds = 600 * 60;
    assert!(met(&hero, &walking(2)));
    assert!(!met(&hero, &walking(3)));
    let sword = with_requirements(vec![ClassRequirement::PassiveAtLeast {
        passive: "weapon_sword".to_owned(),
        level: 3,
    }]);
    assert!(!met(&hero, &sword));
    let hero = trained(hero, WeaponType::Sword, 3);
    assert!(met(&hero, &sword));
    let unknown = with_requirements(vec![ClassRequirement::PassiveAtLeast {
        passive: "nope".to_owned(),
        level: 2,
    }]);
    assert!(!met(&hero, &unknown));
}

#[test]
fn locked_options_count_unmet_classes_by_kind_without_naming_them() {
    // 모험가: 기본 직업은 모두 미충족이라 잠김, 전직은 이벤트 직업만 대상이다.
    let defs = classes();
    let locked = locked_options(&defs, &hero());
    let basic = defs.iter().filter(|d| d.kind == ClassKind::Basic).count();
    assert_eq!(
        locked.iter().filter(|k| **k == ClassKind::Basic).count(),
        basic
    );
    assert!(locked.iter().all(|kind| *kind != ClassKind::Starting));
    // 요건을 채운 직업은 잠김에서 빠지고 후보로 간다.
    let ready = knows(trained(hero(), WeaponType::Sword, 3), "power_strike");
    let after = locked_options(&defs, &ready);
    assert_eq!(after.len(), locked.len() - open_offers(&defs, &ready).len());
}

#[test]
fn locked_advanced_classes_show_only_after_a_basic_class_is_chosen() {
    let defs = classes();
    let ready = knows(trained(hero(), WeaponType::Staff, 3), "fireball");
    let mage = choose_class(&defs, &ready, Job::Mage).unwrap().character;
    let locked = locked_options(&defs, &mage);
    assert!(locked.iter().all(|kind| *kind == ClassKind::Advanced));
    assert!(!locked.is_empty());
    // 기본 직업이 되면 이미 가진 직업은 잠김에 없다.
    let trader = knows(mage, "trade_sense");
    assert_eq!(locked_options(&defs, &trader).len(), locked.len() - 1);
}
