//! 종결의 영토·세력 반영: 점령(통제권·경비병·안정도·위험), 방어 성공, 손실이 병력에서 빠지는지.

use living_world_domain::faction::Diplomacy;
use living_world_protocol::EventBody;
use living_world_rules::movement::region_bonus;

use super::*;
use crate::world::faction::danger_bonuses;
use crate::world::war::constants::OCCUPIED_STABILITY;

fn troops(state: &WorldState, faction: &FactionId) -> u32 {
    state.politics.faction(faction).unwrap().resources.troops
}

#[test]
fn occupation_hands_the_territory_over_with_a_garrison_and_low_stability() {
    let (mut state, id) = conflict_world(0);
    let peace = builtin_state().unwrap();
    let (orcs_before, kingdom_before) = (troops(&peace, &orcs()), troops(&peace, &kingdom()));
    let guards_before = peace.politics.territory(&north()).unwrap().garrison;
    advance(&mut state, 48);
    let territory = state.politics.territory(&north()).unwrap();
    assert_eq!(territory.controller, orcs());
    assert_eq!(territory.stability, OCCUPIED_STABILITY);
    assert!(territory.has_guards(), "생존 공격군 일부가 경비병이 된다");
    // 손실은 세력 병력에서 빠진다 (병력이 늘지 않고, 투입한 만큼 줄었다가 생존자만 돌아온다).
    let orcs_after = troops(&state, &orcs());
    assert!(orcs_after + territory.garrison < orcs_before);
    assert!(troops(&state, &kingdom()) < kingdom_before + guards_before);
    // 통제권 변경 이벤트가 사건을 원인으로 가리킨다.
    let shifts: Vec<_> = log(&state)
        .into_iter()
        .filter_map(|e| match e.body {
            EventBody::TerritoryChanged {
                region_id,
                from,
                to,
                cause,
            } => Some((region_id, from, to, cause.map(|c| c.0))),
            _ => None,
        })
        .collect();
    assert_eq!(shifts, [(north(), kingdom(), orcs(), Some(id.0.clone()))]);
    assert_eq!(
        state
            .politics
            .faction(&orcs())
            .unwrap()
            .diplomacy_with(&kingdom()),
        Some(Diplomacy::War)
    );
}

#[test]
fn an_occupied_region_is_more_dangerous_until_it_stabilizes() {
    let (mut state, _) = conflict_world(0);
    let bonus_of = |state: &WorldState| {
        danger_bonuses(&state.politics)
            .into_iter()
            .find(|b| b.region == north())
            .map_or(0, |b| b.bonus)
    };
    // 전쟁 중: 활성 적대 사건의 위험 가산.
    let risk = template("orc_border_conflict").unwrap().risk_bonus;
    assert_eq!(bonus_of(&state), risk);
    advance(&mut state, 48);
    // 점령 직후: 사건은 끝났지만 영토가 불안정해 가산이 남는다.
    assert_eq!(bonus_of(&state), region_bonus(0, OCCUPIED_STABILITY));
    assert!(bonus_of(&state) > 0);
    // 안정을 되찾으면 사라진다.
    state
        .politics
        .territory_mut(&north())
        .unwrap()
        .shift_stability(30);
    assert_eq!(bonus_of(&state), 0);
}

#[test]
fn a_held_defense_raises_stability_and_returns_the_guards() {
    let (mut state, _) = conflict_world(1);
    let before = builtin_state()
        .unwrap()
        .politics
        .territory(&north())
        .unwrap()
        .clone();
    help(&mut state, 10);
    advance(&mut state, 48);
    let after = state.politics.territory(&north()).unwrap();
    assert_eq!(after.controller, kingdom());
    assert!(after.stability > before.stability);
    assert!(after.has_guards(), "살아남은 경비병은 영토로 돌아온다");
    assert!(after.garrison <= before.garrison);
    assert!(
        troops(&state, &orcs()) < 400,
        "공격군 손실은 세력 병력에서 빠진다"
    );
    assert!(
        log(&state)
            .iter()
            .all(|e| !matches!(e.body, EventBody::TerritoryChanged { .. }))
    );
}

#[test]
fn troops_over_the_cap_become_guards_instead_of_vanishing() {
    let mut state = builtin_state().unwrap();
    let cap = state.politics.faction(&kingdom()).unwrap().troops_cap;
    state
        .politics
        .faction_mut(&kingdom())
        .unwrap()
        .resources
        .troops = cap - 5;
    let guards = |state: &WorldState| -> Vec<u32> {
        state
            .politics
            .territories
            .iter()
            .filter(|t| t.controller == kingdom())
            .map(|t| t.garrison)
            .collect()
    };
    let before = guards(&state);
    super::super::settle::send_back(&mut state.politics, &kingdom(), 12);
    assert_eq!(troops(&state, &kingdom()), cap);
    // 넘친 7명은 왕국 영토 중 경비병이 가장 적은 곳(북쪽 숲, 20)에 간다.
    let after = guards(&state);
    assert_eq!(after.iter().sum::<u32>(), before.iter().sum::<u32>() + 7);
    assert_eq!(state.politics.territory(&north()).unwrap().garrison, 20 + 7);
}
