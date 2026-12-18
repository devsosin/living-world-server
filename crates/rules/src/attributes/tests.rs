use living_world_domain::attributes::{AttributeId, Attributes, PartSource};
use living_world_domain::character::{Character, ProficiencyBonus, WeaponProficiency};
use living_world_domain::ids::ItemId;
use living_world_domain::item::{Item, WeaponType};
use living_world_domain::stats::{StatId, crit_basis_points, move_speed_percent};
use living_world_domain::world::static_world;

use super::*;
use crate::stamina::stamina_max_of;
use crate::tests::character_at;

fn catalog() -> Vec<Item> {
    static_world().unwrap().items
}

fn geared() -> Character {
    let mut hero = character_at("a");
    hero.level = 5;
    hero.allocated.vitality = 2;
    hero.equipment.weapon = Some(ItemId::new("dagger"));
    hero.equipment.armor = Some(ItemId::new("chain_mail"));
    hero
}

fn field(attributes: Attributes, id: AttributeId) -> u32 {
    match id {
        AttributeId::MaxHp => attributes.max_hp,
        AttributeId::MaxMp => attributes.max_mp,
        AttributeId::Attack => attributes.attack,
        AttributeId::Defense => attributes.defense,
        AttributeId::Accuracy => attributes.accuracy,
        AttributeId::Evasion => attributes.evasion,
        AttributeId::CritChance
        | AttributeId::MoveSpeed
        | AttributeId::AttackSpeed
        | AttributeId::StaminaMax => 0,
    }
}

#[test]
fn parts_add_up_to_the_value_and_the_value_is_the_effective_stat() {
    let hero = geared();
    let proficiency = ProficiencyBonus {
        attack_percent: 6,
        accuracy_percent: 6,
        ..Default::default()
    };
    let effective = hero.effective_stats(&catalog(), proficiency);
    let entries = attribute_entries(&hero, &catalog(), proficiency);
    assert_eq!(entries.len(), 6);
    for entry in &entries {
        let sum: i64 = entry.parts.iter().map(|part| part.value).sum();
        assert_eq!(sum, i64::from(entry.value), "{:?}", entry.id);
        assert_eq!(entry.value, field(effective, entry.id), "{:?}", entry.id);
    }
}

#[test]
fn each_source_names_where_the_points_came_from() {
    let hero = geared();
    let proficiency = ProficiencyBonus {
        attack_percent: 30,
        accuracy_percent: 0,
        ..Default::default()
    };
    let entries = attribute_entries(&hero, &catalog(), proficiency);
    let attack = entries
        .iter()
        .find(|e| e.id == AttributeId::Attack)
        .unwrap();
    let sources: Vec<_> = attack
        .parts
        .iter()
        .map(|p| (p.source, p.reference.as_str()))
        .collect();
    assert_eq!(
        sources,
        [
            (PartSource::Stat, "str+agi"),
            (PartSource::Gear, "dagger"),
            (PartSource::Mastery, "dagger")
        ]
    );
    let defense = entries
        .iter()
        .find(|e| e.id == AttributeId::Defense)
        .unwrap();
    assert!(
        defense
            .parts
            .iter()
            .any(|p| p.source == PartSource::Gear && p.reference == "chain_mail" && p.value == 4)
    );
    assert!(
        defense
            .parts
            .iter()
            .all(|p| p.source != PartSource::Mastery)
    );
}

#[test]
fn stat_entries_show_the_total_with_training_inside_but_no_training_line() {
    let mut hero = geared();
    hero.trained.agility = 1;
    let entries = stat_entries(&hero);
    assert_eq!(entries.len(), 4);
    for entry in &entries {
        let shown = entry.base + entry.growth + entry.allocated;
        // 수련 몫은 합계에만 들어가고 구성에는 따로 나오지 않는다 (design/33 가시성 목록).
        let trained = hero.trained.get(entry.id);
        assert_eq!(entry.total, shown + trained);
        assert_eq!(entry.total, hero.stat_totals(hero.level).get(entry.id));
    }
    let vit = entries.iter().find(|e| e.id == StatId::Vit).unwrap();
    assert_eq!((vit.base, vit.growth, vit.allocated), (8, 3, 2));
    let agi = entries.iter().find(|e| e.id == StatId::Agi).unwrap();
    assert_eq!((agi.base, agi.growth, agi.total), (3, 4, 3 + 4 + 1));
}

#[test]
fn the_preview_matches_what_the_allocation_really_does() {
    let mut hero = geared();
    hero.unspent_points = 4;
    let none = ProficiencyBonus::default();
    let preview = preview_allocation(&hero, &catalog(), none, StatId::Str, 3);
    let before = hero.effective_stats(&catalog(), none);
    for _ in 0..3 {
        hero.allocate_stat(StatId::Str).unwrap();
    }
    let after = hero.effective_stats(&catalog(), none);
    for change in &preview {
        assert_eq!(change.before, field(before, change.id));
        assert_eq!(change.after, field(after, change.id));
    }
    let changed: Vec<_> = preview.iter().map(|c| c.id).collect();
    assert_eq!(changed, [AttributeId::Attack, AttributeId::Defense]);
    assert!(preview_allocation(&hero, &catalog(), none, StatId::Int, 0).is_empty());
}

#[test]
fn passive_parts_name_the_passives_and_still_add_up() {
    let hero = geared();
    let proficiency = ProficiencyBonus {
        attack_percent: 3,
        max_hp_percent: 8,
        max_mp_percent: 6,
        defense_flat: 2,
        ..Default::default()
    };
    let effective = hero.effective_stats(&catalog(), proficiency);
    for entry in attribute_entries(&hero, &catalog(), proficiency) {
        let sum: i64 = entry.parts.iter().map(|part| part.value).sum();
        assert_eq!(sum, i64::from(entry.value), "{:?}", entry.id);
        assert_eq!(entry.value, field(effective, entry.id), "{:?}", entry.id);
        let passive = entry.parts.iter().any(|p| p.source == PartSource::Passive);
        let expects = matches!(entry.id, AttributeId::MaxHp | AttributeId::Defense);
        if entry.id != AttributeId::MaxMp {
            assert_eq!(passive, expects, "{:?}", entry.id);
        }
    }
}

#[test]
fn combat_entries_parts_add_up_and_follow_the_formulas() {
    let mut hero = geared();
    hero.allocated.agility = 20;
    let entries = combat_entries(&hero, &catalog());
    assert_eq!(entries.len(), 3);
    for entry in &entries {
        let sum: i64 = entry.parts.iter().map(|part| part.value).sum();
        assert_eq!(sum, i64::from(entry.value), "{:?}", entry.id);
    }
    let derived = combat_derived(&hero, &catalog());
    let agility = hero.stat_totals(hero.level).agility;
    assert_eq!(derived.crit_basis_points, crit_basis_points(agility));
    assert_eq!(derived.move_speed_percent, move_speed_percent(agility));
    assert!(derived.move_speed_percent <= 125);
}

#[test]
fn attack_speed_mastery_part_uses_the_weapon_family_and_shares_the_cap() {
    let mut hero = geared();
    hero.allocated.agility = 300;
    hero.weapon_proficiency = vec![WeaponProficiency {
        weapon_type: WeaponType::Dagger,
        counter: u32::MAX,
    }];
    let attack_speed = |hero: &Character| {
        combat_entries(hero, &catalog())
            .into_iter()
            .find(|e| e.id == AttributeId::AttackSpeed)
            .unwrap()
    };
    let capped = attack_speed(&hero);
    assert_eq!(capped.value, 125, "민첩 300 + 단검 숙련은 공유 상한");
    let sum: i64 = capped.parts.iter().map(|p| p.value).sum();
    assert_eq!(sum, 125, "상한으로 잘린 만큼 항목에서 빠진다");
    // 상한 아래(민첩 배분 0, 단검 5단계)에서는 두 부분이 따로 보인다.
    hero.allocated.agility = 0;
    hero.level = 1;
    hero.weapon_proficiency[0].counter = 0;
    let none = attack_speed(&hero);
    assert!(
        none.parts.iter().all(|p| p.source != PartSource::Mastery),
        "숙련 기록이 없으면 숙련 항목이 없다"
    );
    hero.weapon_proficiency[0].counter = u32::MAX;
    let level = hero.weapon_proficiency[0].level();
    let split = attack_speed(&hero);
    let mastery: Vec<_> = split
        .parts
        .iter()
        .filter(|p| p.source == PartSource::Mastery)
        .collect();
    assert_eq!(mastery.len(), 1);
    assert_eq!(mastery[0].reference, "dagger");
    assert_eq!(mastery[0].value, i64::from(3 * (level - 1)));
    assert_eq!(split.value, none.value + 3 * (level - 1));
}

#[test]
fn unit_combat_uses_the_player_formulas_without_mastery_and_multiplies_species_speed() {
    use super::{unit_combat_derived, unit_combat_entries};
    for agility in [0, 6, 20, 80, 400] {
        let derived = unit_combat_derived(agility, 100);
        assert_eq!(derived.crit_basis_points, crit_basis_points(agility));
        assert_eq!(derived.move_speed_percent, move_speed_percent(agility));
        assert!(derived.attack_speed_percent <= 125);
        let entries = unit_combat_entries(agility, 100);
        for entry in &entries {
            let sum: i64 = entry.parts.iter().map(|part| part.value).sum();
            assert_eq!(sum, i64::from(entry.value), "{:?}", entry.id);
        }
    }
    // 종 속도 120% 의 몬스터: 능력치 배율을 곱하고, 구성의 base 가 종 속도다.
    let derived = unit_combat_derived(0, 120);
    assert_eq!(derived.move_speed_percent, 120);
    let entries = unit_combat_entries(25, 120);
    let moved = entries
        .iter()
        .find(|e| e.id == AttributeId::MoveSpeed)
        .unwrap();
    assert_eq!(moved.value, 120 * move_speed_percent(25) / 100);
    assert_eq!(moved.parts[0].value, 120);
}

#[test]
fn an_agility_preview_includes_crit_move_and_attack_speed() {
    let mut hero = geared();
    hero.unspent_points = 30;
    let none = ProficiencyBonus::default();
    let preview = preview_allocation(&hero, &catalog(), none, StatId::Agi, 30);
    let before = combat_derived(&hero, &catalog());
    for _ in 0..30 {
        hero.allocate_stat(StatId::Agi).unwrap();
    }
    let after = combat_derived(&hero, &catalog());
    let find = |id| preview.iter().find(|change| change.id == id).unwrap();
    let crit = find(AttributeId::CritChance);
    assert_eq!(
        (crit.before, crit.after),
        (before.crit_basis_points, after.crit_basis_points)
    );
    let moved = find(AttributeId::MoveSpeed);
    assert_eq!(
        (moved.before, moved.after),
        (before.move_speed_percent, after.move_speed_percent)
    );
    let attack = find(AttributeId::AttackSpeed);
    assert_eq!(
        (attack.before, attack.after),
        (before.attack_speed_percent, after.attack_speed_percent)
    );
    assert!(crit.after > crit.before);
    // 힘 배분은 파생 3종을 건드리지 않는다.
    let strength = preview_allocation(&geared(), &catalog(), none, StatId::Str, 1);
    assert!(strength.iter().all(|c| c.id != AttributeId::CritChance));
}

#[test]
fn dagger_training_adds_a_passive_crit_part_under_the_hard_cap() {
    let mut hero = geared();
    hero.allocated.agility = 20;
    let weapon = catalog()
        .iter()
        .find(|item| item.weapon_type == Some(WeaponType::Dagger))
        .map(|item| item.id.clone())
        .expect("단검");
    hero.equipment.weapon = Some(weapon);
    let plain = combat_derived(&hero, &catalog()).crit_basis_points;
    hero.weapon_proficiency.push(WeaponProficiency {
        weapon_type: WeaponType::Dagger,
        counter: 150,
    });
    let trained = combat_derived(&hero, &catalog()).crit_basis_points;
    assert_eq!(trained, plain + 400, "5 단계 +4%p");
    let crit = combat_entries(&hero, &catalog())
        .into_iter()
        .find(|entry| entry.id == AttributeId::CritChance)
        .unwrap();
    let sum: i64 = crit.parts.iter().map(|part| part.value).sum();
    assert_eq!(sum, i64::from(crit.value));
    assert!(
        crit.parts
            .iter()
            .any(|p| p.source == PartSource::Passive && p.value == 400)
    );
}

#[test]
fn stamina_max_entry_splits_vitality_and_walking_and_adds_up() {
    let mut hero = geared();
    let plain = stamina_entry(&hero);
    assert_eq!(plain.id, AttributeId::StaminaMax);
    assert_eq!(plain.parts.len(), 1);
    assert_eq!(plain.parts[0].source, PartSource::Stat);
    let vitality = hero.stat_totals(hero.level).vitality;
    assert_eq!(plain.value, 60 + 5 * vitality);

    hero.passives.add_walking(0, 100 * 3_600, 0);
    let walked = stamina_entry(&hero);
    assert!(walked.value > plain.value);
    assert_eq!(walked.parts[1].source, PartSource::Passive);
    let sum: i64 = walked.parts.iter().map(|part| part.value).sum();
    assert_eq!(sum, i64::from(walked.value));
    assert_eq!(walked.value, stamina_max_of(&hero));
}
