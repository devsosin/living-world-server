//! 무인 시나리오 균형 (SRV-42): 시드를 바꿔 가며 플레이어 없이 게임 15일을 돌려 결과의 분포를 본다.
//! 분포는 `cargo test -p world-engine unattended -- --nocapture` 로 출력한다.

use std::collections::BTreeMap;

use living_world_domain::faction::Diplomacy;
use living_world_domain::ids::FactionId;
use living_world_domain::time::GameTime;
use living_world_protocol::{EventBody, WarOutcome};

use super::*;

const SEEDS: u64 = 40;
const TICKS: u64 = 60;

/// 한 시드의 무인 결과.
struct Run {
    wars: Vec<WarOutcome>,
    /// 오크·왕국 외교 상태를 틱마다 적은 것.
    relation: Vec<Diplomacy>,
}

fn unattended(seed: u64) -> (Run, WorldState) {
    let mut state = world();
    state.politics.reseed(seed);
    let (orcs, kingdom) = (
        FactionId::new("redfang_orcs"),
        FactionId::new("arden_kingdom"),
    );
    let mut relation = Vec::new();
    for n in 1..=TICKS {
        tick(&mut state, GameTime(START + n * TICK_SECONDS));
        let orcs = state.politics.faction(&orcs).unwrap();
        relation.push(orcs.diplomacy_with(&kingdom).unwrap());
    }
    let wars = logged(&state)
        .iter()
        .filter_map(|e| match &e.body {
            EventBody::WarReport {
                outcome: Some(outcome),
                ..
            } => Some(*outcome),
            _ => None,
        })
        .collect();
    (Run { wars, relation }, state)
}

#[test]
fn unattended_runs_stay_valid_and_the_outcomes_vary() {
    let mut first_wars: BTreeMap<String, u32> = BTreeMap::new();
    let mut all_wars: BTreeMap<String, u32> = BTreeMap::new();
    let mut relations: BTreeMap<String, u32> = BTreeMap::new();
    let mut with_a_war = 0;
    for seed in 0..SEEDS {
        let (run, state) = unattended(seed);
        for faction in &state.politics.factions {
            assert!(faction.check().is_ok(), "seed {seed}: {faction:?}");
        }
        assert!(state.politics.wars.len() <= 1, "seed {seed}");
        if let Some(first) = run.wars.first() {
            with_a_war += 1;
            *first_wars.entry(format!("{first:?}")).or_default() += 1;
        }
        for war in &run.wars {
            *all_wars.entry(format!("{war:?}")).or_default() += 1;
        }
        for state in run.relation {
            *relations.entry(format!("{state:?}")).or_default() += 1;
        }
    }
    println!(
        "unattended first war outcomes ({SEEDS} seeds × {TICKS} ticks): {first_wars:?} (war in {with_a_war})"
    );
    println!("unattended every war ({SEEDS} seeds × {TICKS} ticks): {all_wars:?}");
    println!("unattended orc–kingdom relation ticks: {relations:?}");
    // 오크 연쇄는 어느 시드에서나 국경전까지 가고, 결과가 한쪽으로만 쏠리지 않으며, 외교가 평화에 고정되지 않는다.
    assert_eq!(with_a_war, SEEDS);
    // 첫 국경전은 시드와 무관하게 비슷한 병력비로 시작해 같은 결과가 나온다. 연쇄가 되풀이되면서 결과가 갈린다.
    assert!(all_wars.len() >= 2, "{all_wars:?}");
    assert!(relations.len() >= 2, "{relations:?}");
}

#[test]
fn an_occupation_moves_the_border_and_a_held_defense_does_not() {
    for seed in 0..SEEDS {
        let (run, state) = unattended(seed);
        let occupied = run
            .wars
            .iter()
            .filter(|o| **o == WarOutcome::Occupied)
            .count();
        let shifts = kinds(&state).iter().filter(|k| **k == "territory").count();
        assert_eq!(shifts, occupied, "seed {seed}: {:?}", run.wars);
    }
}
