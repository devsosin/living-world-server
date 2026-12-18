use living_world_domain::character::{Character, StatKind};
use living_world_domain::ids::SkillId;
use living_world_domain::item::WeaponType;
use living_world_domain::world::static_world;

use super::*;

fn hero() -> Character {
    let mut character = static_world().unwrap().character;
    character.skills.clear();
    character.skill_progress.clear();
    character
}

fn skill(id: &str) -> SkillId {
    SkillId::new(id)
}

#[allow(clippy::fn_params_excessive_bools)]
fn battle(
    won: bool,
    lowest: u32,
    weapon: Option<(WeaponType, u32)>,
    taken: u32,
    army: bool,
) -> SkillEvent {
    SkillEvent::BattleEnded {
        won,
        lowest_hp_percent: lowest,
        weapon_hits: weapon,
        hits_taken: taken,
        with_army: army,
    }
}

#[test]
fn fill_is_quantized_to_quarters_and_hidden_at_max() {
    let table = [
        (0, Some(0.0)),
        (2, Some(0.0)),
        (3, Some(0.25)),
        (5, Some(0.5)),
        (9, Some(0.75)),
        (10, Some(0.0)),
        (20, Some(0.5)),
        (29, Some(0.75)),
        (149, Some(0.75)),
        (150, None),
        (9_999, None),
    ];
    for (counter, fill) in table {
        assert_eq!(mastery_fill(counter), fill, "{counter}");
    }
}

#[test]
fn training_raises_mastery_at_the_thresholds_and_ignores_undiscovered_skills() {
    let mut character = hero();
    assert_eq!(train_skill(&mut character, &skill("guard"), 50), None);
    character.discover_skill(skill("guard"));
    assert_eq!(train_skill(&mut character, &skill("guard"), 9), None);
    assert_eq!(train_skill(&mut character, &skill("guard"), 1), Some(2));
    assert_eq!(train_skill(&mut character, &skill("guard"), 200), Some(5));
    assert_eq!(train_skill(&mut character, &skill("guard"), 1), None);
}

#[test]
fn scouting_is_discovered_by_the_first_sign_investigation_only() {
    let mut character = hero();
    assert_eq!(
        apply_event(&mut character, &SkillEvent::SignInvestigated),
        [skill("scouting")]
    );
    assert!(apply_event(&mut character, &SkillEvent::SignInvestigated).is_empty());
    assert_eq!(character.mastery_of(&skill("scouting")), Some(1));
}

#[test]
fn weapon_hits_in_one_battle_discover_the_matching_skill_only() {
    let mut character = hero();
    let none = apply_event(
        &mut character,
        &battle(true, 90, Some((WeaponType::Sword, 4)), 0, false),
    );
    assert!(none.is_empty());
    let wrong = apply_event(
        &mut character,
        &battle(true, 90, Some((WeaponType::Dagger, 9)), 0, false),
    );
    assert!(wrong.is_empty());
    let sword = apply_event(
        &mut character,
        &battle(true, 90, Some((WeaponType::Sword, 5)), 0, false),
    );
    assert_eq!(sword, [skill("power_strike")]);
    let staff = apply_event(
        &mut character,
        &battle(true, 90, Some((WeaponType::Staff, 5)), 0, false),
    );
    assert_eq!(staff, [skill("fireball")]);
    let bow = apply_event(
        &mut character,
        &battle(false, 90, Some((WeaponType::Bow, 7)), 0, false),
    );
    assert_eq!(bow, [skill("aimed_shot")]);
}

#[test]
fn guard_needs_a_won_battle_that_dipped_below_half_hp() {
    let mut character = hero();
    assert!(apply_event(&mut character, &battle(false, 10, None, 0, false)).is_empty());
    assert!(apply_event(&mut character, &battle(true, 50, None, 0, false)).is_empty());
    assert_eq!(
        apply_event(&mut character, &battle(true, 49, None, 0, false)),
        [skill("guard")]
    );
}

#[test]
fn iron_skin_and_leadership_use_cumulative_counters() {
    let mut character = hero();
    assert!(apply_event(&mut character, &battle(true, 90, None, 29, false)).is_empty());
    assert_eq!(
        apply_event(&mut character, &battle(false, 90, None, 1, false)),
        [skill("iron_skin")]
    );
    for _ in 0..2 {
        assert!(apply_event(&mut character, &battle(true, 90, None, 0, true)).is_empty());
    }
    assert!(
        apply_event(&mut character, &battle(true, 90, None, 0, false)).is_empty(),
        "부대 없는 승리는 세지 않는다"
    );
    assert_eq!(
        apply_event(&mut character, &battle(true, 90, None, 0, true)),
        [skill("leadership")]
    );
}

#[test]
fn tracking_needs_scouting_mastery_two_when_a_trail_chain_finishes() {
    let mut character = hero();
    assert!(apply_event(&mut character, &SkillEvent::TrailChainCompleted).is_empty());
    character.discover_skill(skill("scouting"));
    assert!(apply_event(&mut character, &SkillEvent::TrailChainCompleted).is_empty());
    train_skill(&mut character, &skill("scouting"), 10);
    assert_eq!(
        apply_event(&mut character, &SkillEvent::TrailChainCompleted),
        [skill("tracking")]
    );
}

#[test]
fn capture_rest_and_trade_conditions() {
    let mut character = hero();
    assert_eq!(
        apply_event(&mut character, &SkillEvent::CaptureAttempted),
        [skill("taming")]
    );
    assert!(apply_event(&mut character, &SkillEvent::RestEnded { hp_percent: 30 }).is_empty());
    assert_eq!(
        apply_event(&mut character, &SkillEvent::RestEnded { hp_percent: 29 }),
        [skill("field_medicine")]
    );
    for _ in 0..9 {
        assert!(apply_event(&mut character, &SkillEvent::Traded { distinct: true }).is_empty());
    }
    assert!(apply_event(&mut character, &SkillEvent::Traded { distinct: false }).is_empty());
    assert_eq!(
        apply_event(&mut character, &SkillEvent::Traded { distinct: true }),
        [skill("trade_sense")]
    );
}

#[test]
fn haggling_is_never_discovered() {
    let mut character = hero();
    for _ in 0..50 {
        apply_event(&mut character, &SkillEvent::Traded { distinct: true });
    }
    assert!(!character.has_skill(&skill("haggling")));
}

#[test]
fn the_same_events_give_the_same_discoveries() {
    let events = [
        SkillEvent::SignInvestigated,
        battle(true, 20, Some((WeaponType::Sword, 6)), 40, true),
        SkillEvent::CaptureAttempted,
    ];
    let run = || {
        let mut character = hero();
        let found: Vec<_> = events
            .iter()
            .flat_map(|e| apply_event(&mut character, e))
            .collect();
        (found, character)
    };
    assert_eq!(run(), run());
}

#[test]
fn requirements_report_the_first_unmet_stat_with_values() {
    let world = static_world().unwrap();
    let power_strike = world
        .skills
        .iter()
        .find(|s| s.id.0 == "power_strike")
        .unwrap();
    let mut stats = world.character.stats;
    stats.attack = 9;
    assert_eq!(
        check_requirements(power_strike, &stats),
        Err(RequirementUnmet {
            stat: StatKind::Attack,
            required: 10,
            actual: 9
        })
    );
    stats.attack = 10;
    assert_eq!(check_requirements(power_strike, &stats), Ok(()));
    let taming = world.skills.iter().find(|s| s.id.0 == "taming").unwrap();
    assert_eq!(check_requirements(taming, &stats), Ok(()), "요건 없음");
}

#[test]
fn weapon_proficiency_levels_up_and_gives_three_percent_per_level() {
    let mut character = hero();
    assert_eq!(
        record_weapon_hits(&mut character, WeaponType::Sword, 9),
        None
    );
    assert_eq!(
        record_weapon_hits(&mut character, WeaponType::Sword, 1),
        Some(2)
    );
    assert_eq!(record_weapon_hits(&mut character, WeaponType::Bow, 1), None);
    let bonus = proficiency_bonus(&character, Some(WeaponType::Sword));
    assert_eq!((bonus.attack_percent, bonus.accuracy_percent), (6, 6));
    assert_eq!(
        proficiency_bonus(&character, Some(WeaponType::Staff)),
        Default::default()
    );
    assert_eq!(proficiency_bonus(&character, None), Default::default());
    // 계열별로 따로 쌓인다.
    assert_eq!(character.weapon_proficiency.len(), 2);
}

#[test]
fn effective_stats_apply_the_equipped_weapon_family_bonus_rounded_down() {
    let world = static_world().unwrap();
    let weapon = world
        .items
        .iter()
        .find(|i| i.weapon_type == Some(WeaponType::Sword))
        .unwrap();
    let mut character = hero();
    character.level = 10;
    character.equipment.weapon = Some(weapon.id.clone());
    let plain = effective_stats(&character, &world.items);
    record_weapon_hits(&mut character, WeaponType::Sword, 150);
    let boosted = effective_stats(&character, &world.items);
    assert_eq!(boosted.attack, plain.attack + plain.attack * 15 / 100);
    assert_eq!(boosted.accuracy, plain.accuracy + plain.accuracy * 15 / 100);
    assert_eq!(boosted.max_hp, plain.max_hp);
    assert_eq!(effective_stats(&character, &world.items), boosted, "결정적");
}

#[test]
fn migrated_taming_mastery_reproduces_the_old_capture_input() {
    let character = static_world().unwrap().character;
    assert_eq!(character.taming, 3);
    assert_eq!(
        character.mastery_of(&skill("taming")),
        Some(character.taming)
    );
}

#[test]
fn fireball_is_discovered_at_mastery_one_for_the_starting_character() {
    let character = static_world().unwrap().character;
    assert_eq!(character.mastery_of(&skill("fireball")), Some(1));
    assert_eq!(mastery_fill(0), Some(0.0));
}

#[test]
fn skill_family_attack_swaps_only_the_main_stat_formula() {
    let world = static_world().unwrap();
    let sword = world
        .items
        .iter()
        .find(|i| i.weapon_type == Some(WeaponType::Sword))
        .unwrap();
    let mut character = hero();
    character.level = 10;
    character.allocated.intellect += 30;
    character.equipment.weapon = Some(sword.id.clone());
    let own = effective_stats(&character, &world.items).attack;
    let sword_family = skill_family_attack(&character, &world.items, WeaponType::Sword);
    let staff_family = skill_family_attack(&character, &world.items, WeaponType::Staff);
    assert_eq!(sword_family, own, "장착 계열과 같으면 그대로");
    assert!(
        staff_family > own,
        "지능을 올린 검사의 화염구는 지능 식: {staff_family} > {own}"
    );
    let mut bare = character.clone();
    bare.equipment.weapon = None;
    assert_eq!(
        staff_family,
        skill_family_attack(&bare, &world.items, WeaponType::Staff),
        "다른 무기를 들어도 주문은 맨손의 지능 식이다 (그 무기의 가산·숙련 없음)"
    );
}

mod learn {
    use living_world_domain::attributes::Attributes;
    use living_world_domain::character::{
        LearnCondition, Skill, SkillKind, SkillLearn, SkillTier, StatKind,
    };
    use living_world_domain::ids::RegionId;
    use living_world_domain::stats::StatId;

    use super::{hero, skill};
    use crate::skill::{LearnContext, learn_met};

    fn def(conditions: Vec<LearnCondition>) -> Skill {
        Skill {
            id: skill("guard"),
            name: "방어".into(),
            kind: SkillKind::Passive,
            requirements: Vec::new(),
            mastery_effects: Vec::new(),
            icon: None,
            tier: SkillTier::Basic,
            scales_as: None,
            learn: Some(SkillLearn {
                hint: "…".into(),
                conditions,
            }),
        }
    }

    fn context<'a>() -> LearnContext<'a> {
        LearnContext {
            enemy_uses: 0,
            survived: true,
            won: true,
            user_defeated: false,
            lowest_hp_percent: 100,
            region: None,
            stats: Attributes {
                max_hp: 50,
                max_mp: 10,
                attack: 5,
                defense: 5,
                accuracy: 5,
                evasion: 5,
            },
        }
    }

    #[test]
    fn surviving_the_skill_counts_uses_across_battles_and_needs_survival() {
        let mut hero = hero();
        let guard = def(vec![LearnCondition::SurvivedSkill { times: 3 }]);
        let mut ctx = context();
        ctx.enemy_uses = 2;
        assert!(!learn_met(&mut hero, &guard, &ctx));
        ctx.survived = false;
        assert!(!learn_met(&mut hero, &guard, &ctx), "쓰러지면 세지 않는다");
        ctx.survived = true;
        ctx.enemy_uses = 1;
        assert!(learn_met(&mut hero, &guard, &ctx));
    }

    #[test]
    fn defeating_the_user_needs_a_win_over_the_user() {
        let mut hero = hero();
        let guard = def(vec![LearnCondition::DefeatUser { times: 1 }]);
        let mut ctx = context();
        ctx.enemy_uses = 1;
        assert!(!learn_met(&mut hero, &guard, &ctx));
        ctx.user_defeated = true;
        ctx.won = false;
        assert!(!learn_met(&mut hero, &guard, &ctx));
        ctx.won = true;
        assert!(learn_met(&mut hero, &guard, &ctx));
    }

    #[test]
    fn near_death_needs_the_skill_used_and_survival_under_the_threshold() {
        let mut hero = hero();
        let guard = def(vec![LearnCondition::NearDeath { hp_percent: 20 }]);
        let mut ctx = context();
        ctx.lowest_hp_percent = 10;
        assert!(
            !learn_met(&mut hero, &guard, &ctx),
            "그 스킬을 쓴 적이 없다"
        );
        ctx.enemy_uses = 1;
        assert!(learn_met(&mut hero, &guard, &ctx));
        ctx.lowest_hp_percent = 30;
        assert!(!learn_met(&mut hero, &guard, &ctx));
    }

    #[test]
    fn state_conditions_read_mastery_stats_and_region_and_any_one_suffices() {
        let mut hero = hero();
        hero.discover_skill(skill("scouting"));
        let by_mastery = def(vec![LearnCondition::RelatedMastery {
            skill: skill("scouting"),
            level: 1,
        }]);
        assert!(learn_met(&mut hero, &by_mastery, &context()));
        let too_much = def(vec![LearnCondition::RelatedMastery {
            skill: skill("scouting"),
            level: 3,
        }]);
        assert!(!learn_met(&mut hero, &too_much, &context()));
        let stat = def(vec![LearnCondition::StatAtLeast {
            stat: StatKind::MaxHp,
            min: 50,
        }]);
        assert!(learn_met(&mut hero, &stat, &context()));
        let base = def(vec![LearnCondition::StatBaseAtLeast {
            stat: StatId::Str,
            min: hero.stat_totals(hero.level).strength + 1,
        }]);
        assert!(!learn_met(&mut hero, &base, &context()));
        hero.trained.strength += 1;
        assert!(learn_met(&mut hero, &base, &context()));
        let passive = def(vec![LearnCondition::PassiveAtLeast {
            passive: "toughness".to_owned(),
            level: 2,
        }]);
        assert!(!learn_met(&mut hero, &passive, &context()));
        hero.passives.toughness_hits = 40;
        assert!(learn_met(&mut hero, &passive, &context()));
        let region = RegionId::new("north_woods");
        let place = def(vec![LearnCondition::InRegion {
            region: region.clone(),
        }]);
        let mut ctx = context();
        assert!(!learn_met(&mut hero, &place, &ctx));
        ctx.region = Some(&region);
        assert!(learn_met(&mut hero, &place, &ctx));
        let either = def(vec![
            LearnCondition::InRegion {
                region: RegionId::new("south_marsh"),
            },
            LearnCondition::StatAtLeast {
                stat: StatKind::MaxHp,
                min: 50,
            },
        ]);
        assert!(learn_met(&mut hero, &either, &context()));
    }

    #[test]
    fn a_skill_without_learn_data_is_never_learned_and_unknown_types_are_rejected() {
        let mut hero = hero();
        let mut none = def(Vec::new());
        none.learn = None;
        assert!(!learn_met(&mut hero, &none, &context()));
        assert!(serde_json::from_str::<LearnCondition>(r#"{"type":"nope"}"#).is_err());
    }
}
