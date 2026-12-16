//! 개체 변이 등급 점검 (D-045 B 수치 조정용): 등급별 늑대·멧돼지 한 마리와 레벨 1·3·5 모험가가 맞붙는 승률·길이·HP 손실.
//! 표 출력: `cargo test -p living-world-rules variant_balance -- --ignored --nocapture`.

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::monster::{Rarity, Variant};
use living_world_domain::world::static_world;

use super::fixtures::*;
use crate::battle::*;
use crate::variant::{resolve_effects, roll_variant, variant_stats};

const SEED: u64 = 7;
/// 등급마다 서로 다른 개체 수와 개체당 전투 시드 수.
const INDIVIDUALS: usize = 30;
const BATTLES_EACH: u64 = 5;

const fn adventurer(grown: u32) -> Attributes {
    Attributes {
        max_hp: 70 + 10 * grown,
        max_mp: 22 + 6 * grown,
        attack: 8 + 2 * grown,
        defense: 4 + grown,
        accuracy: 5 + grown,
        evasion: 3 + grown,
    }
}

/// 조건에 맞는 변이를 `INDIVIDUALS` 개 모은다.
fn sample(species: &str, wanted: impl Fn(&Variant) -> bool) -> Vec<Variant> {
    let world = static_world().unwrap();
    let def = world.species.iter().find(|s| s.id.0 == species).unwrap();
    (0u64..)
        .map(|key| roll_variant(SEED, key, def, &world.variant_titles, &world.variant_traits))
        .filter(|variant| wanted(variant))
        .take(INDIVIDUALS)
        .collect()
}

fn duel_row(species: &str, rarity: Option<Rarity>, player_level: u32) -> (f64, f64, f64) {
    let world = static_world().unwrap();
    let def = world.species.iter().find(|s| s.id.0 == species).unwrap();
    let skills: Vec<Ability> = def
        .skills
        .iter()
        .filter_map(|id| Ability::parse_skill(id))
        .collect();
    let variants = sample(species, |v| v.rarity == rarity);
    let (mut wins, mut ticks, mut loss, mut total) = (0u32, 0u32, 0.0, 0u32);
    for variant in &variants {
        let stats = variant_stats(def, 1, Some(variant), &world.variant_traits);
        let effects = resolve_effects(variant, &world.variant_traits);
        for seed in 0..BATTLES_EACH {
            let parts = vec![
                participant(1, Side::Allied, true, adventurer(player_level - 1)),
                participant(100, Side::Hostile, false, stats),
            ];
            let mut setup = BattleSetup::new(BattleId(seed), seed, parts);
            setup.unit_speeds = vec![(EntityId(100), effects.speed(def.speed()))];
            setup.unit_traits = vec![(EntityId(100), effects)];
            setup.unit_skills = vec![(EntityId(100), skills.clone())];
            let (state, _) = run(setup);
            wins += u32::from(matches!(state.outcome, Some(BattleOutcome::Victory(_))));
            ticks += state.tick;
            loss += state
                .units
                .iter()
                .filter(|u| u.is_player_character)
                .map(|u| 1.0 - u.hp_ratio())
                .sum::<f64>();
            total += 1;
        }
    }
    let n = f64::from(total);
    (
        f64::from(wins) * 100.0 / n,
        f64::from(ticks) / n / 5.0,
        loss * 100.0 / n,
    )
}

#[test]
#[ignore = "밸런스 표 출력용"]
fn variant_balance_table() {
    for species in ["wolf", "forest_boar", "orc_scout"] {
        println!("-- {species}: 모험가 레벨별 1대1 (승률 % / 초 / 플레이어 HP 손실 %)");
        for level in [1, 3, 5] {
            for (label, rarity) in [
                ("일반", None),
                ("특이", Some(Rarity::Uncommon)),
                ("희귀", Some(Rarity::Rare)),
                ("전설", Some(Rarity::Legendary)),
            ] {
                let (win, secs, hp) = duel_row(species, rarity, level);
                println!("Lv{level} {label}: win {win:>5.1}%  sec {secs:>5.1}  hp_lost {hp:>5.1}%");
            }
        }
    }
}
