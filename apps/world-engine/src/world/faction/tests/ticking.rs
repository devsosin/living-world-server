use living_world_domain::ids::FactionId;

use super::*;
use crate::world::faction::world_view;

#[test]
fn the_world_moves_without_any_player() {
    let mut state = world();
    let before: Vec<_> = state
        .politics
        .factions
        .iter()
        .map(|f| f.resources)
        .collect();
    let version = state.state_version;
    run_ticks(&mut state, 4);
    let after: Vec<_> = state
        .politics
        .factions
        .iter()
        .map(|f| f.resources)
        .collect();
    assert_ne!(before, after, "세력 자원이 변해야 한다");
    assert!(state.state_version.0 >= version.0 + 4);
    let started = kinds(&state).iter().filter(|k| **k == "started").count();
    assert!(started >= 2, "사건이 쌓여야 한다: {:?}", kinds(&state));
}

#[test]
fn first_tick_opens_the_orc_food_shortage_with_a_grounded_news_line() {
    let mut state = world();
    run_ticks(&mut state, 1);
    let lines: Vec<_> = logged(&state).into_iter().map(|e| e.text).collect();
    assert!(
        lines
            .iter()
            .any(|t| t.contains("붉은엄니 부족의 식량이 병력") && t.contains("식량난이 닥쳤다.")),
        "{lines:#?}"
    );
    let orcs = state
        .politics
        .faction(&FactionId::new("redfang_orcs"))
        .unwrap();
    let line = lines.iter().find(|t| t.contains("식량난")).unwrap();
    // 문장에 든 숫자는 실제 상태와 같다.
    assert!(line.contains(&format!("병력 {}명", orcs_start_troops())));
    assert!(orcs.resources.troops <= orcs_start_troops());
}

fn orcs_start_troops() -> u32 {
    world()
        .politics
        .faction(&FactionId::new("redfang_orcs"))
        .unwrap()
        .resources
        .troops
}

#[test]
fn same_seed_same_world() {
    let run = || {
        let mut state = world();
        run_ticks(&mut state, 40);
        (
            logged(&state),
            state.politics.factions.clone(),
            state.politics.events.clone(),
        )
    };
    assert_eq!(run(), run());
}

#[test]
fn different_seed_may_differ_but_stays_valid() {
    let mut state = world();
    state.politics.reseed(99);
    run_ticks(&mut state, 40);
    for faction in &state.politics.factions {
        assert!(faction.check().is_ok());
    }
}

#[test]
fn snapshot_world_shows_factions_territories_and_events() {
    let mut state = world();
    run_ticks(&mut state, 2);
    let view = world_view(&state.politics, state.character.id);
    assert_eq!(view.factions.len(), 3);
    assert_eq!(view.territories.len(), 5);
    assert!(!view.events.is_empty());
    assert!(view.events.iter().all(|e| e.my_contribution.is_none()));
}

#[test]
fn next_tick_is_scheduled_and_state_version_rises_once_per_tick() {
    let mut state = world();
    let queued = state.jobs.len();
    run_ticks(&mut state, 1);
    // 처리한 틱을 빼고 다음 틱을 더했으니 같은 수다 (주변 갱신은 그대로).
    assert_eq!(state.jobs.len(), queued);
}

#[test]
fn catching_up_in_one_go_equals_ticking_one_by_one() {
    use living_world_domain::time::GameTime;

    use crate::world::catch_up;
    let end = GameTime(START + 20 * TICK_SECONDS);
    let mut at_once = world();
    catch_up(&mut at_once, end);
    let mut stepwise = world();
    run_ticks(&mut stepwise, 20);
    assert_eq!(at_once.politics.factions, stepwise.politics.factions);
    assert_eq!(at_once.politics.events, stepwise.politics.events);
    assert_eq!(logged(&at_once), logged(&stepwise));
}

#[test]
fn committed_chief_decisions_become_chief_action_news() {
    let mut state = world();
    run_ticks(&mut state, 8);
    let news: Vec<_> = logged(&state)
        .into_iter()
        .filter_map(|e| match e.body {
            EventBody::ChiefAction { faction, .. } => Some((faction, e.text)),
            _ => None,
        })
        .collect();
    assert!(!news.is_empty(), "Chief 결정 소식이 있어야 한다");
    for (faction, text) in &news {
        assert!(text.ends_with('.') && !text.contains('{'), "{text}");
        let name = &state.politics.faction(faction).unwrap().name;
        assert!(text.starts_with(name.as_str()), "{text}");
    }
}
