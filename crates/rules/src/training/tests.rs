use living_world_domain::character::{Character, HiddenProgress};
use living_world_domain::stats::StatId;
use living_world_domain::world::static_world;

use super::*;
use crate::attributes::stat_entries;

fn def(source: TrainingSource) -> TrainingDef {
    training_def(&static_world().unwrap().training, source)
        .unwrap()
        .clone()
}

fn hero(level: u32) -> Character {
    let mut character = static_world().unwrap().character;
    character.level = level;
    character
}

#[test]
fn a_hundred_dummy_hits_give_one_strength_and_the_next_needs_more() {
    let mut character = hero(70);
    for day_hit in 0..99 {
        assert_eq!(
            credit(&mut character, 1, &def(TrainingSource::DummyMelee), 1),
            None,
            "{day_hit}"
        );
    }
    let up = credit(&mut character, 1, &def(TrainingSource::DummyMelee), 1);
    assert_eq!(
        up,
        Some(Trained {
            stat: StatId::Str,
            gained: 1
        })
    );
    assert_eq!(character.trained.get(StatId::Str), 1);
    // 다음 날: 두 번째 포인트는 T×(1+1/4) = 125타.
    for _ in 0..124 {
        assert_eq!(
            credit(&mut character, 2, &def(TrainingSource::DummyMelee), 1),
            None
        );
    }
    assert!(credit(&mut character, 2, &def(TrainingSource::DummyMelee), 1).is_some());
}

#[test]
fn the_requirement_grows_with_each_point_up_to_the_cap() {
    assert_eq!(required(0), PROGRESS_SCALE);
    assert_eq!(required(4), PROGRESS_SCALE * 2);
    assert_eq!(required(7) * 100, PROGRESS_SCALE * 275);
}

#[test]
fn at_most_one_point_per_stat_per_game_day() {
    let mut character = hero(70);
    assert!(credit(&mut character, 5, &def(TrainingSource::DummyMelee), 100).is_some());
    // 같은 날 얼마를 더 쳐도 막대가 차지 않는다 (이월하지 않는다).
    assert_eq!(
        credit(&mut character, 5, &def(TrainingSource::DummyMelee), 10_000),
        None
    );
    assert_eq!(character.training.get(StatId::Str).progress, 0);
    assert_eq!(character.trained.get(StatId::Str), 1);
    // 다른 스탯은 같은 날에도 오른다.
    assert!(credit(&mut character, 5, &def(TrainingSource::StaffDummy), 60).is_some());
    assert!(credit(&mut character, 6, &def(TrainingSource::DummyMelee), 125).is_some());
}

#[test]
fn the_level_cap_opens_with_the_level() {
    assert_eq!(level_cap(1), 1);
    assert_eq!(level_cap(9), 1);
    assert_eq!(level_cap(10), 2);
    assert_eq!(level_cap(69), 7);
    assert_eq!(level_cap(70), 8);
    assert_eq!(level_cap(999), 8);
    let mut low = hero(1);
    assert!(credit(&mut low, 1, &def(TrainingSource::DummyMelee), 100).is_some());
    // 레벨 1 의 상한은 +1: 다음 날 아무리 쳐도 오르지 않고 막대도 쌓이지 않는다.
    assert_eq!(
        credit(&mut low, 2, &def(TrainingSource::DummyMelee), 100_000),
        None
    );
    assert_eq!(low.training.get(StatId::Str).progress, 0);
    low.level = 10;
    assert!(credit(&mut low, 3, &def(TrainingSource::DummyMelee), 125).is_some());
}

#[test]
fn a_hero_never_trains_past_plus_eight_even_at_level_999() {
    let mut character = hero(999);
    for day in 0..40 {
        credit(
            &mut character,
            day,
            &def(TrainingSource::DummyMelee),
            10_000,
        );
    }
    assert_eq!(character.trained.get(StatId::Str), 8);
}

#[test]
fn every_source_fills_its_own_stat_at_its_base_threshold() {
    // (활동, 스탯, 첫 +1 에 필요한 횟수)
    let table = [
        (TrainingSource::DummyMelee, StatId::Str, 100),
        (TrainingSource::MeleeHit, StatId::Str, 500),
        (TrainingSource::HitTaken, StatId::Vit, 200),
        (TrainingSource::Evade, StatId::Agi, 150),
        (TrainingSource::MpSkill, StatId::Int, 80),
        (TrainingSource::StaffDummy, StatId::Int, 60),
        // 걷기: 1200 분, 달리기: 600 분 (초 단위로 센다).
        (TrainingSource::MovingSecond, StatId::Vit, 1_200 * 60),
        (TrainingSource::RunningSecond, StatId::Agi, 600 * 60),
    ];
    for (source, stat, threshold) in table {
        assert_eq!(def(source).stat, stat);
        let mut character = hero(70);
        assert_eq!(
            credit(&mut character, 1, &def(source), threshold - 1),
            None,
            "{source:?}"
        );
        assert!(
            credit(&mut character, 1, &def(source), 1).is_some(),
            "{source:?}"
        );
    }
}

#[test]
fn rows_report_the_bar_the_cap_and_whats_left_today() {
    let mut character = hero(20);
    credit(&mut character, 3, &def(TrainingSource::DummyMelee), 50);
    credit(&mut character, 3, &def(TrainingSource::MpSkill), 80);
    let rows = training_rows(&character, 3);
    assert_eq!(rows.len(), 4);
    let strength = rows.iter().find(|r| r.stat == StatId::Str).unwrap();
    assert_eq!(strength.progress * 2, strength.next_at);
    assert_eq!((strength.cap, strength.daily_left), (3, 1));
    let intellect = rows.iter().find(|r| r.stat == StatId::Int).unwrap();
    assert_eq!((intellect.gained, intellect.daily_left), (1, 0));
    // 다음 날이면 다시 얻을 수 있다.
    let next = training_rows(&character, 4);
    assert_eq!(
        next.iter()
            .find(|r| r.stat == StatId::Int)
            .unwrap()
            .daily_left,
        1
    );
}

fn kingdom() -> Vec<TrainingStage> {
    static_world().unwrap().training_stages
}

#[test]
fn the_kingdom_window_is_open_at_the_gate_within_the_level_band() {
    let stages = kingdom();
    let open = |location: Option<&str>, level| {
        window_at(&stages, location, level).map(|window| (window.stage.id.clone(), window.open))
    };
    assert_eq!(open(Some("gate"), 1), Some(("kingdom".into(), true)));
    assert_eq!(open(Some("gate"), 20), Some(("kingdom".into(), true)));
    // 구간 경계 바로 밖, 장소 밖, 이동 중은 닫혀 있고 단계는 그대로 보인다.
    assert_eq!(open(Some("gate"), 21), Some(("kingdom".into(), false)));
    assert_eq!(open(Some("arden_farm"), 5), Some(("kingdom".into(), false)));
    assert_eq!(open(None, 5), Some(("kingdom".into(), false)));
    // 장소로 돌아오면 다시 열린다 (D-153 A: 장소는 구간 안에서 자유롭게 오간다).
    assert_eq!(open(Some("gate"), 5), Some(("kingdom".into(), true)));
    assert_eq!(window_at(&[], Some("gate"), 1), None);
}

#[test]
fn only_the_open_stage_feeds_hidden_progress() {
    let stages = kingdom();
    assert!(open_stage(&stages, Some("gate"), 20).is_some());
    assert!(open_stage(&stages, Some("gate"), 21).is_none());
    assert!(open_stage(&stages, Some("arden_farm"), 1).is_none());
    assert!(open_stage(&stages, None, 1).is_none());
}

#[test]
fn the_window_closes_by_level_only_when_the_level_crosses_the_band_edge() {
    let stage = &kingdom()[0];
    assert!(closed_by_level(stage, 20, 21));
    assert!(closed_by_level(stage, 19, 23));
    assert!(!closed_by_level(stage, 19, 20));
    assert!(
        !closed_by_level(stage, 21, 22),
        "이미 닫힌 뒤에는 다시 알리지 않는다"
    );
}

fn kingdom_stage() -> TrainingStage {
    kingdom().remove(0)
}

fn strikes(character: &mut Character, stage: &TrainingStage, day: u64, count: u32) {
    for _ in 0..count {
        credit_hidden(character, stage, day);
    }
}

#[test]
fn twenty_five_strikes_make_one_hidden_point_and_the_seed_sets_the_numbers() {
    let stage = kingdom_stage();
    assert_eq!(
        (
            stage.hidden_stat,
            stage.point_cap,
            stage.daily_cap,
            stage.hits_per_point
        ),
        (StatId::Str, 40, 20, 25)
    );
    let mut character = hero(5);
    strikes(&mut character, &stage, 1, 24);
    assert_eq!(character.hidden_points("kingdom"), 0);
    assert_eq!(
        credit_hidden(&mut character, &stage, 1),
        HiddenStrike::Point { points: 1 }
    );
    assert_eq!(character.hidden_points("kingdom"), 1);
    assert_eq!(
        credit_hidden(&mut character, &stage, 1),
        HiddenStrike::Counted
    );
}

#[test]
fn hidden_points_stop_at_twenty_a_game_day_and_forty_in_all() {
    let stage = kingdom_stage();
    let mut character = hero(5);
    strikes(&mut character, &stage, 7, 25 * 20);
    assert_eq!(character.hidden_points("kingdom"), 20);
    // 같은 날 더 쳐도 오르지 않고 타수도 쌓이지 않는다.
    assert_eq!(
        credit_hidden(&mut character, &stage, 7),
        HiddenStrike::DayCapped
    );
    assert!(!hidden_open(&character, &stage, 7));
    assert!(hidden_open(&character, &stage, 8));
    strikes(&mut character, &stage, 8, 25 * 20);
    assert_eq!(character.hidden_points("kingdom"), 40);
    assert_eq!(
        credit_hidden(&mut character, &stage, 9),
        HiddenStrike::Capped
    );
    assert!(!hidden_open(&character, &stage, 9));
    assert_eq!(character.hidden_points("kingdom"), 40);
}

#[test]
fn the_tier_is_a_coarse_five_step_and_never_the_number() {
    let stage = kingdom_stage();
    let mut character = hero(5);
    let tier = |character: &Character| hidden_tier(character, &stage);
    assert_eq!(tier(&character), 0);
    let mut seen = Vec::new();
    for points in 0..=40u32 {
        character.hidden.clear();
        if points > 0 {
            character.hidden.push(HiddenProgress {
                stage: "kingdom".into(),
                stat: StatId::Str,
                points,
                hits: 0,
                day: 0,
                day_points: 0,
            });
        }
        seen.push(tier(&character));
    }
    assert!(
        seen.windows(2).all(|pair| pair[0] <= pair[1]),
        "단계는 줄지 않는다"
    );
    assert_eq!(seen.iter().copied().max(), Some(4));
    assert_eq!(
        (seen[0], seen[1], seen[13], seen[14], seen[39], seen[40]),
        (0, 1, 1, 2, 3, 4)
    );
    assert_eq!(HIDDEN_PHRASES.len(), 5);
    assert_eq!(hidden_phrase(0), HIDDEN_PHRASES[0]);
    assert_eq!(hidden_phrase(9), HIDDEN_PHRASES[4]);
}

#[test]
fn four_points_are_one_strength_added_into_the_existing_formula() {
    use living_world_domain::character::HIDDEN_POINTS_PER_STAT;
    let mut character = hero(10);
    let before = character.stat_totals(10);
    character.hidden.push(HiddenProgress {
        stage: "kingdom".into(),
        stat: StatId::Str,
        points: 3,
        hits: 0,
        day: 0,
        day_points: 0,
    });
    assert_eq!(character.stat_totals(10), before, "3점은 아직 +0");
    character.hidden[0].points = 40;
    assert_eq!(HIDDEN_POINTS_PER_STAT, 4);
    assert_eq!(character.stat_totals(10).strength, before.strength + 10);
    assert_eq!(character.stat_totals(10).vitality, before.vitality);
    // 구성에는 숨은 값이 없다: 합계만 오르고 수련(trained)은 그대로다.
    let entry = stat_entries(&character)
        .into_iter()
        .find(|entry| entry.id == StatId::Str)
        .unwrap();
    assert_eq!(entry.total, before.strength + 10);
    assert_eq!(entry.trained, 0);
}
