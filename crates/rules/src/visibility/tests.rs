use living_world_domain::party::{Member, Party, PartyId, Presence};

use super::*;

const ME: EntityId = EntityId(1);
const MATE: EntityId = EntityId(2);
const STRANGER: EntityId = EntityId(3);

fn book() -> PartyBook {
    let member = |character| Member {
        character,
        presence: Presence::Online,
    };
    PartyBook {
        parties: vec![Party {
            id: PartyId(1),
            leader: ME,
            members: vec![member(ME), member(MATE)],
        }],
        ..PartyBook::default()
    }
}

#[test]
fn a_party_member_is_exact_at_any_distance() {
    assert_eq!(grade(&book(), ME, MATE, 0.0, 5.0), Visibility::Exact);
    assert_eq!(grade(&book(), ME, MATE, 99.0, 5.0), Visibility::Exact);
    assert_eq!(grade(&book(), MATE, ME, 99.0, 0.8), Visibility::Exact);
}

#[test]
fn a_stranger_is_coarse_inside_the_radius_and_hidden_outside() {
    assert_eq!(grade(&book(), ME, STRANGER, 5.0, 5.0), Visibility::Coarse);
    assert_eq!(grade(&book(), ME, STRANGER, 5.01, 5.0), Visibility::Hidden);
}

#[test]
fn nobody_sees_themselves_and_a_partyless_viewer_sees_everyone_as_a_stranger() {
    assert_eq!(grade(&book(), ME, ME, 0.0, 5.0), Visibility::Hidden);
    assert_eq!(
        grade(&PartyBook::default(), ME, MATE, 1.0, 5.0),
        Visibility::Coarse
    );
}

#[test]
fn another_party_is_a_stranger() {
    assert_eq!(grade(&book(), STRANGER, MATE, 1.0, 5.0), Visibility::Coarse);
}
