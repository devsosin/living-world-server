use super::*;

#[test]
fn muster_splits_by_percent_and_keeps_every_soldier() {
    let split = [
        (UnitClass::Infantry, 50),
        (UnitClass::Archer, 20),
        (UnitClass::Cavalry, 30),
    ];
    for troops in [0, 1, 7, 99, 240, 333] {
        let squads = muster(1, troops, &split);
        assert_eq!(squads.iter().map(|s| s.troops).sum::<u32>(), troops);
        assert!(squads.iter().all(|s| s.troops > 0));
    }
    let squads = muster(4, 240, &split);
    assert_eq!(
        squads
            .iter()
            .map(|s| (s.id, s.class, s.troops))
            .collect::<Vec<_>>(),
        [
            (4, UnitClass::Infantry, 120),
            (5, UnitClass::Archer, 48),
            (6, UnitClass::Cavalry, 72)
        ]
    );
}

#[test]
fn boost_scales_progress_onto_zero_to_the_cap() {
    assert_eq!(boost_percent(0, 400), 0);
    assert_eq!(boost_percent(200, 400), MAX_BOOST_PERCENT / 2);
    assert_eq!(boost_percent(400, 400), MAX_BOOST_PERCENT);
    assert_eq!(boost_percent(9_999, 400), MAX_BOOST_PERCENT);
    assert_eq!(boost_percent(5, 0), 0);
}

#[test]
fn phase_seed_depends_on_world_event_and_phase() {
    let base = phase_seed(7, "evt_5", 1);
    assert_eq!(base, phase_seed(7, "evt_5", 1));
    assert_ne!(base, phase_seed(8, "evt_5", 1));
    assert_ne!(base, phase_seed(7, "evt_6", 1));
    assert_ne!(base, phase_seed(7, "evt_5", 2));
}

#[test]
fn conclude_ends_the_war_once_without_fighting() {
    let state = border_war();
    let (ended, report) = conclude(&state, WarOutcome::Truce);
    assert_eq!(ended.outcome, Some(WarOutcome::Truce));
    assert_eq!(report.status, WarStatus::Ended);
    assert_eq!(ended.attacker, state.attacker);
    let (again, _) = conclude(&ended, WarOutcome::Occupied);
    assert_eq!(again.outcome, Some(WarOutcome::Truce));
}
