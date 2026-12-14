use super::*;

#[test]
fn template_ids_are_unique_and_chain_links_exist() {
    let all = templates();
    assert!(all.len() >= 10);
    for (i, t) in all.iter().enumerate() {
        assert!(
            all[i + 1..].iter().all(|other| other.id != t.id),
            "{}",
            t.id
        );
        for next in [t.next.on_success, t.next.on_setback].into_iter().flatten() {
            assert!(template(next).is_some(), "{} -> {next}", t.id);
        }
        assert!(t.goal > 0 && t.duration_hours > 0);
    }
    assert!(SPAWNABLE_TEMPLATES.iter().all(|id| template(id).is_some()));
}

#[test]
fn every_template_accepts_at_least_one_contribution() {
    for t in templates() {
        assert!(
            t.weights.supply + t.weights.scout + t.weights.hunt > 0,
            "{}",
            t.id
        );
    }
}

#[test]
fn terminal_states() {
    assert!(!EventState::Proposed.is_terminal());
    assert!(!EventState::Active.is_terminal());
    assert!(EventState::Resolved.is_terminal());
    assert!(EventState::Expired.is_terminal());
    assert!(EventState::Cancelled.is_terminal());
}
