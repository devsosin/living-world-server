use living_world_domain::monster::{MonsterSpecies, Rarity, StatRolls, TraitInfo, Variant};
use living_world_domain::world::{StaticWorld, static_world};

use super::*;

const SEED: u64 = 20_261_216;

fn world() -> StaticWorld {
    static_world().unwrap()
}

fn species<'a>(world: &'a StaticWorld, id: &str) -> &'a MonsterSpecies {
    world.species.iter().find(|s| s.id.0 == id).unwrap()
}

fn variant_of(world: &StaticWorld, id: &str, key: u64) -> Variant {
    roll_variant(
        SEED,
        key,
        species(world, id),
        &world.variant_titles,
        &world.variant_traits,
    )
}

#[test]
fn the_same_seed_and_key_always_give_the_same_variant() {
    let world = world();
    for key in 0..200 {
        assert_eq!(
            variant_of(&world, "wolf", key),
            variant_of(&world, "wolf", key)
        );
    }
    assert_ne!(hash(SEED, 1, "rarity"), hash(SEED, 2, "rarity"));
    assert_ne!(hash(SEED, 1, "rarity"), hash(SEED + 1, 1, "rarity"));
    assert_ne!(hash(SEED, 1, "rarity"), hash(SEED, 1, "stat_attack"));
}

#[test]
fn rarity_tiers_follow_the_documented_thresholds() {
    let mut counts = [0u32; 4];
    let samples = 200_000u64;
    for key in 0..samples {
        let slot = match roll_rarity(SEED, key) {
            None => 0,
            Some(Rarity::Uncommon) => 1,
            Some(Rarity::Rare) => 2,
            Some(Rarity::Legendary) => 3,
        };
        counts[slot] += 1;
    }
    let share = |n: u32| f64::from(n) / samples as f64;
    assert!(
        (share(counts[3]) - 0.003).abs() < 0.0015,
        "legendary {counts:?}"
    );
    assert!((share(counts[2]) - 0.02).abs() < 0.004, "rare {counts:?}");
    assert!(
        (share(counts[1]) - 0.10).abs() < 0.01,
        "uncommon {counts:?}"
    );
    assert!((share(counts[0]) - 0.877).abs() < 0.01, "normal {counts:?}");
}

#[test]
fn stat_rolls_stay_in_range_and_cover_both_ends() {
    let (mut low, mut high) = (0i8, 0i8);
    for key in 0..5_000 {
        let rolls = roll_stat_rolls(SEED, key);
        for value in [
            rolls.max_hp,
            rolls.attack,
            rolls.defense,
            rolls.accuracy,
            rolls.evasion,
        ] {
            assert!((-8..=8).contains(&value));
            low = low.min(value);
            high = high.max(value);
        }
    }
    assert_eq!((low, high), (-8, 8));
}

#[test]
fn trait_counts_match_the_tier_and_never_repeat() {
    let world = world();
    let mut seen = [false; 3];
    for key in 0..60_000 {
        let variant = variant_of(&world, "forest_boar", key);
        let expected = match variant.rarity {
            None => 0,
            Some(Rarity::Uncommon) => 1,
            Some(_) => 2,
        };
        assert_eq!(variant.traits.len(), expected);
        if variant.traits.len() == 2 {
            assert_ne!(variant.traits[0].id, variant.traits[1].id);
        }
        assert_eq!(variant.title.is_some(), expected > 0);
        if let Some(rarity) = variant.rarity {
            seen[match rarity {
                Rarity::Uncommon => 0,
                Rarity::Rare => 1,
                Rarity::Legendary => 2,
            }] = true;
        }
    }
    assert_eq!(seen, [true; 3]);
}

#[test]
fn titles_use_the_first_trait_modifier_and_the_species_name() {
    let world = world();
    let found = (0..5_000)
        .map(|key| variant_of(&world, "wolf", key))
        .find(|variant| variant.traits.first().is_some_and(|t| t.id == "one_eyed"))
        .unwrap();
    assert_eq!(found.title.as_deref(), Some("외눈 늑대"));
}

#[test]
fn species_without_trait_rows_are_always_normal() {
    let world = world();
    for key in 0..20_000 {
        let variant = variant_of(&world, "orc_warchief", key);
        assert!(variant.rarity.is_none() && variant.traits.is_empty());
        assert!(variant.stat_rolls.is_some());
    }
}

#[test]
fn descriptions_show_the_scaled_value() {
    let world = world();
    let def = world
        .variant_traits
        .iter()
        .find(|d| d.id == "thick_hide")
        .unwrap();
    assert_eq!(describe(def, Some(Rarity::Uncommon)), "방어가 15% 높다.");
    assert_eq!(describe(def, Some(Rarity::Rare)), "방어가 22% 높다.");
    assert_eq!(describe(def, Some(Rarity::Legendary)), "방어가 30% 높다.");
}

#[test]
fn no_variant_leaves_the_species_stats_unchanged() {
    let world = world();
    for id in ["wolf", "forest_boar", "orc_scout"] {
        let s = species(&world, id);
        for level in 1..=10 {
            assert_eq!(
                variant_stats(s, level, None, &world.variant_traits),
                s.stats_at(level)
            );
        }
    }
}

#[test]
fn deviation_scales_the_base_and_growth_is_added_on_top() {
    let world = world();
    let wolf = species(&world, "wolf");
    let rolls = StatRolls {
        max_hp: 8,
        attack: -8,
        defense: 0,
        accuracy: 5,
        evasion: -5,
    };
    let variant = Variant {
        stat_rolls: Some(rolls),
        ..Variant::default()
    };
    let base = variant_stats(wolf, 1, Some(&variant), &world.variant_traits);
    // 40·1.08=43.2→43, 9·0.92=8.28→8, 3, 6·1.05=6.3→6, 6·0.95=5.7→6.
    assert_eq!((base.max_hp, base.attack, base.defense), (43, 8, 3));
    assert_eq!((base.accuracy, base.evasion), (6, 6));
    let grown = variant_stats(wolf, 10, Some(&variant), &world.variant_traits);
    let plain = wolf.stats_at(10);
    // 증가분은 편차의 영향을 받지 않는다 (더하기).
    assert_eq!(grown.max_hp - base.max_hp, plain.max_hp - wolf.stats.max_hp);
    assert_eq!(grown.attack - base.attack, plain.attack - wolf.stats.attack);
}

#[test]
fn stat_traits_scale_with_the_rarity_and_apply_after_growth() {
    let world = world();
    let boar = species(&world, "forest_boar");
    let make = |rarity| Variant {
        rarity: Some(rarity),
        title: Some("철갑 멧돼지".into()),
        traits: vec![TraitInfo {
            id: "thick_hide".into(),
            name: String::new(),
            description: String::new(),
        }],
        stat_rolls: None,
    };
    let plain = boar.stats_at(5);
    let uncommon = variant_stats(
        boar,
        5,
        Some(&make(Rarity::Uncommon)),
        &world.variant_traits,
    );
    let legendary = variant_stats(
        boar,
        5,
        Some(&make(Rarity::Legendary)),
        &world.variant_traits,
    );
    // 방어 +15% / +30% (레벨 성장 뒤 값에 곱한다), 다른 능력치는 그대로.
    assert_eq!(uncommon.defense, (plain.defense * 115 + 50) / 100);
    assert_eq!(legendary.defense, (plain.defense * 130 + 50) / 100);
    assert_eq!(
        (uncommon.attack, uncommon.max_hp),
        (plain.attack, plain.max_hp)
    );
    // 알 수 없는 특성 ID 는 무시한다 (카탈로그에서 사라진 특성).
    let mut ghost = make(Rarity::Rare);
    ghost.traits[0].id = "retired".into();
    assert_eq!(
        variant_stats(boar, 5, Some(&ghost), &world.variant_traits),
        plain
    );
}

#[test]
fn capture_and_xp_multipliers_follow_the_tier() {
    assert_eq!(capture_percent(None), 100);
    assert_eq!(
        [Rarity::Uncommon, Rarity::Rare, Rarity::Legendary].map(|r| capture_percent(Some(r))),
        [90, 75, 60]
    );
    assert_eq!(scaled_xp(30, None), 30);
    assert_eq!(scaled_xp(35, Some(Rarity::Uncommon)), 42);
    assert_eq!(scaled_xp(35, Some(Rarity::Rare)), 52);
    assert_eq!(scaled_xp(35, Some(Rarity::Legendary)), 87);
}

#[test]
fn a_captured_unit_inherits_the_variant_and_keeps_it_through_level_ups() {
    use living_world_domain::EntityId;
    use living_world_domain::unit::UnitKind;

    use crate::army::unit_from_tamed;
    use crate::capture::TamedMonster;
    use crate::growth::grant_xp;

    let world = world();
    // 스탯 시트가 없는 종(옛 경로)으로 확인한다: 시트가 있는 경로는 `army/tests/sheet.rs` 가 본다.
    let boar = &MonsterSpecies {
        base_stats: None,
        growth_milli: None,
        ..species(&world, "forest_boar").clone()
    };
    let variant = Variant {
        rarity: Some(Rarity::Rare),
        title: Some("철갑 멧돼지".into()),
        traits: vec![TraitInfo {
            id: "thick_hide".into(),
            name: "두꺼운 가죽".into(),
            description: String::new(),
        }],
        stat_rolls: Some(StatRolls {
            max_hp: 4,
            attack: -2,
            defense: 3,
            accuracy: 0,
            evasion: 0,
        }),
    };
    let tamed = TamedMonster {
        id: EntityId(77),
        species: Some(boar.id.clone()),
        stats: boar.stats,
        hp: 9_999,
        tick: 3,
        variant: Some(variant.clone()),
        tamer: None,
    };
    let mut unit = unit_from_tamed(&tamed, Some(boar), &world.variant_traits);
    assert!(matches!(unit.kind, UnitKind::CapturedMonster { .. }));
    assert_eq!(unit.growth.variant.as_ref(), Some(&variant));
    assert_eq!(
        unit.stats,
        variant_stats(boar, 1, Some(&variant), &world.variant_traits)
    );
    assert_eq!(unit.hp, unit.stats.max_hp);
    let gain = grant_xp(&mut unit, Some(boar), &world.variant_traits, 450, 10);
    assert!(gain.level_to > 1);
    assert_eq!(
        unit.stats,
        variant_stats(boar, gain.level_to, Some(&variant), &world.variant_traits)
    );
    assert_eq!(unit.growth.variant.as_ref(), Some(&variant));
    // 변이 없는 포획은 예전과 같다.
    let plain = TamedMonster {
        variant: None,
        ..tamed
    };
    assert_eq!(
        unit_from_tamed(&plain, Some(boar), &world.variant_traits).stats,
        boar.stats
    );
}
