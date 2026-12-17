use living_world_domain::world::static_world;

use super::*;
use crate::tests::character_at;

fn stage() -> TrainingStage {
    static_world().unwrap().training_stages.remove(0)
}

fn value(character: &Character) -> u32 {
    character.affinity.first().map_or(0, |record| record.value)
}

#[test]
fn fifty_hits_make_one_point_up_to_three_a_day() {
    let (mut hero, stage) = (character_at("gate"), stage());
    for _ in 0..49 {
        assert_eq!(credit_hit(&mut hero, &stage, 4), None);
    }
    assert_eq!(value(&hero), 0);
    credit_hit(&mut hero, &stage, 4);
    assert_eq!(value(&hero), 1);
    for _ in 0..(50 * 5) {
        credit_hit(&mut hero, &stage, 4);
    }
    assert_eq!(value(&hero), 3, "하루 +3");
    credit_hit(&mut hero, &stage, 5);
    assert_eq!(hero.affinity[0].hits, 1, "다음 날 타수가 다시 쌓인다");
    for _ in 0..49 {
        credit_hit(&mut hero, &stage, 5);
    }
    assert_eq!(value(&hero), 4);
}

#[test]
fn a_part_time_job_gives_five_up_to_ten_a_day_and_the_last_one_is_trimmed() {
    let (mut hero, stage) = (character_at("gate"), stage());
    credit_job(&mut hero, &stage, 1);
    credit_job(&mut hero, &stage, 1);
    credit_job(&mut hero, &stage, 1);
    assert_eq!(value(&hero), 10);
    credit_job(&mut hero, &stage, 2);
    assert_eq!(value(&hero), 15);
}

#[test]
fn the_first_talk_counts_once_and_the_value_never_passes_the_cap_or_falls() {
    let (mut hero, stage) = (character_at("gate"), stage());
    credit_first_talk(&mut hero, &stage.affinity, 1);
    credit_first_talk(&mut hero, &stage.affinity, 1);
    assert_eq!(value(&hero), 1);
    for day in 0..40 {
        credit_job(&mut hero, &stage, day);
        credit_job(&mut hero, &stage, day);
    }
    assert_eq!(value(&hero), 100);
    credit_job(&mut hero, &stage, 99);
    assert_eq!(value(&hero), 100);
}

#[test]
fn crossing_a_band_edge_is_reported_once() {
    let (mut hero, stage) = (character_at("gate"), stage());
    assert_eq!(band_of(&hero, "class_instructor"), AffinityBand::Stranger);
    credit_job(&mut hero, &stage, 1);
    credit_job(&mut hero, &stage, 1);
    credit_job(&mut hero, &stage, 2);
    let change = credit_job(&mut hero, &stage, 2);
    assert_eq!(value(&hero), 20);
    assert_eq!(
        change,
        Some(BandChange {
            from: AffinityBand::Stranger,
            to: AffinityBand::Acquaintance
        })
    );
    assert_eq!(credit_job(&mut hero, &stage, 3), None);
    assert!(at_least(&hero, "class_instructor", 20));
    assert!(!at_least(&hero, "class_instructor", 50));
    assert!(!at_least(&hero, "nobody", 0));
}
