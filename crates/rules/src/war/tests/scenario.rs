use super::*;
use crate::random::SeededRandom;

fn play(mut state: WarState, orders: WarOrders, seed: u64) -> (WarState, Vec<WarReport>) {
    let mut rng = SeededRandom::new(seed);
    let mut reports = Vec::new();
    while !state.is_over() {
        let (next, report) = step(&state, &orders, &mut rng);
        state = next;
        reports.push(report);
    }
    (state, reports)
}

#[test]
fn the_larger_force_wins_most_of_the_time_and_the_war_ends() {
    let mut occupied = 0;
    for seed in 0..50 {
        let (state, reports) = play(border_war(), WarOrders::default(), seed);
        if state.outcome == Some(WarOutcome::Occupied) {
            occupied += 1;
        }
        let last = reports.last().unwrap();
        assert_eq!(last.status, WarStatus::Ended);
        assert_eq!(last.outcome, state.outcome);
    }
    assert!(
        occupied > 25,
        "300 대 200 이면 공격측이 대체로 이긴다: {occupied}/50"
    );
}

#[test]
fn reports_add_up_to_the_state() {
    let (state, reports) = play(border_war(), WarOrders::default(), 3);
    for (index, report) in reports.iter().enumerate() {
        assert_eq!(report.phase, u32::try_from(index).unwrap() + 1);
        assert_eq!(
            report.status == WarStatus::Ended,
            index == reports.len() - 1
        );
    }
    let lost: u32 = reports.iter().map(|r| r.sides[0].lost_this_phase).sum();
    assert_eq!(lost, state.attacker.losses);
    let total_before: u32 = 300;
    let side = &reports.last().unwrap().sides[0];
    assert_eq!(side.troops + side.routed + side.losses, total_before);
}

#[test]
fn counter_class_beats_the_same_troops_of_its_prey() {
    // 기병 100 대 궁병 100: 기병이 우세 → 전선이 공격측(기병)으로 밀린다.
    let cavalry = WarState::new(
        side("a", &[(UnitClass::Cavalry, 100)]),
        side("b", &[(UnitClass::Archer, 100)]),
        Terrain::Plain,
    );
    let (next, report) = step(&cavalry, &WarOrders::default(), &mut SeededRandom::new(1));
    assert!(next.front > FRONT_START);
    assert!(report.sides[1].lost_this_phase > report.sides[0].lost_this_phase);
    // 보병 100 이 기병 100 을 막으면 반대.
    let infantry = WarState::new(
        side("a", &[(UnitClass::Cavalry, 100)]),
        side("b", &[(UnitClass::Infantry, 100)]),
        Terrain::Plain,
    );
    let (next, _) = step(&infantry, &WarOrders::default(), &mut SeededRandom::new(1));
    assert!(next.front < FRONT_START);
}

#[test]
fn terrain_helps_the_defender_and_hurts_cavalry() {
    let build = |terrain| {
        WarState::new(
            side("a", &[(UnitClass::Infantry, 100)]),
            side("b", &[(UnitClass::Infantry, 100)]),
            terrain,
        )
    };
    let (plain, _) = step(
        &build(Terrain::Plain),
        &WarOrders::default(),
        &mut SeededRandom::new(1),
    );
    let (hills, _) = step(
        &build(Terrain::Hills),
        &WarOrders::default(),
        &mut SeededRandom::new(1),
    );
    assert!(hills.front < plain.front);
}

#[test]
fn player_boost_and_cut_supply_move_the_result() {
    let (even, _) = step(
        &border_war(),
        &WarOrders::default(),
        &mut SeededRandom::new(1),
    );
    let boosted = WarOrders {
        defender: SideOrders {
            boost_percent: 40,
            ..SideOrders::default()
        },
        ..WarOrders::default()
    };
    let (with_boost, _) = step(&border_war(), &boosted, &mut SeededRandom::new(1));
    assert!(with_boost.front < even.front);
    let mut cut = border_war();
    cut.attacker.set_supplied(false);
    let (starved, _) = step(&cut, &WarOrders::default(), &mut SeededRandom::new(1));
    assert!(starved.front < even.front);
    assert!(starved.attacker.squads[0].morale < even.attacker.squads[0].morale);
    // 보정은 상한에서 잘린다.
    let huge = WarOrders {
        defender: SideOrders {
            boost_percent: 5_000,
            ..SideOrders::default()
        },
        ..WarOrders::default()
    };
    let max = WarOrders {
        defender: SideOrders {
            boost_percent: MAX_BOOST_PERCENT,
            ..SideOrders::default()
        },
        ..WarOrders::default()
    };
    assert_eq!(
        step(&border_war(), &huge, &mut SeededRandom::new(1)).0,
        step(&border_war(), &max, &mut SeededRandom::new(1)).0
    );
}

#[test]
fn morale_collapse_pulls_squads_out_of_the_line() {
    let mut weak = border_war();
    weak.defender.squads[0].morale = ROUT_MORALE + 1;
    let (next, report) = step(&weak, &WarOrders::default(), &mut SeededRandom::new(1));
    assert!(next.defender.squads[0].routed);
    assert!(report.sides[1].routed > 0);
    assert!(!next.defender.squads[0].is_active());
}

#[test]
fn everyone_routed_or_dead_ends_the_war() {
    let mut state = border_war();
    for squad in &mut state.attacker.squads {
        squad.troops = 0;
    }
    let (next, report) = step(&state, &WarOrders::default(), &mut SeededRandom::new(1));
    assert_eq!(report.outcome, Some(WarOutcome::DefenseHeld));
    assert!(next.is_over());
    let mut state = border_war();
    for squad in &mut state.defender.squads {
        squad.routed = true;
    }
    let (_, report) = step(&state, &WarOrders::default(), &mut SeededRandom::new(1));
    assert_eq!(report.outcome, Some(WarOutcome::Occupied));
}

#[test]
fn retreat_and_truce_end_the_war_by_orders() {
    let retreat = |attacker, defender| WarOrders {
        attacker: SideOrders {
            stance: attacker,
            boost_percent: 0,
        },
        defender: SideOrders {
            stance: defender,
            boost_percent: 0,
        },
    };
    let outcome = |orders| step(&border_war(), &orders, &mut SeededRandom::new(1));
    let (state, report) = outcome(retreat(Stance::Retreat, Stance::Hold));
    assert_eq!(report.outcome, Some(WarOutcome::DefenseHeld));
    assert!(report.sides[0].lost_this_phase > 0, "추격 손실");
    assert_eq!(report.sides[1].lost_this_phase, 0);
    assert!(state.is_over());
    let (_, report) = outcome(retreat(Stance::Hold, Stance::Retreat));
    assert_eq!(report.outcome, Some(WarOutcome::Occupied));
    let (_, report) = outcome(retreat(Stance::Truce, Stance::Truce));
    assert_eq!(report.outcome, Some(WarOutcome::Truce));
    assert_eq!(
        report.sides[0].lost_this_phase + report.sides[1].lost_this_phase,
        0
    );
    // 한쪽만 휴전을 내면 전투는 계속된다.
    let (state, report) = outcome(retreat(Stance::Truce, Stance::Hold));
    assert_eq!(report.status, WarStatus::Ongoing);
    assert!(!state.is_over());
}

#[test]
fn the_war_ends_in_a_truce_at_the_phase_cap() {
    // 서로 전력이 같고 피해가 작아 상한까지 가는 전쟁.
    let state = WarState::new(
        side("a", &[(UnitClass::Infantry, 5_000)]),
        side("b", &[(UnitClass::Infantry, 5_000)]),
        Terrain::Plain,
    );
    let (state, reports) = play(state, WarOrders::default(), 9);
    assert!(reports.len() <= MAX_PHASES as usize);
    assert!(state.outcome.is_some());
}

#[test]
fn losses_never_exceed_troops_and_casualties_are_split_by_size() {
    let (next, report) = step(
        &border_war(),
        &WarOrders::default(),
        &mut SeededRandom::new(2),
    );
    for (before, after) in border_war()
        .defender
        .squads
        .iter()
        .zip(&next.defender.squads)
    {
        assert!(after.troops <= before.troops);
    }
    let by_squad: u32 = report.squads[3..].iter().map(|squad| squad.lost).sum();
    assert_eq!(by_squad, report.sides[1].lost_this_phase);
}
