//! 던전 보스(광산 감독관) 승률 측정 (SRV-163): 5·6레벨 캐릭터가 시작 부대를 데리고 보스 방에 들어섰을 때의 결과.
//! 수치를 고치는 시험이 아니라 소유자가 난이도를 정할 근거를 만드는 측정이다 (`--ignored` 로만 돈다).
//!
//! `cargo test -p world-engine boss_win_rate -- --ignored --nocapture`
//!
//! 전제: 실제 시드 카탈로그·시작 장비, 플레이어는 자동 조종(첫 틱부터), 물약은 쓰지 않고 HP·MP 가득 찬 채 보스 방에 들어선다.
//! 부대 구성은 성문 주점에서 고용할 수 있는 용병(방패병 → 약탈병 → 척후병 순)이다.

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::ids::{MonsterSpeciesId, RoomId};
use living_world_domain::time::GameTime;
use living_world_domain::unit::{Unit, UnitKind, UnitStatus};
use living_world_protocol::{BattleEndInfo, BattleResult, Encounter};
use living_world_rules::battle::{BattleCommand, replay};
use living_world_rules::dungeon::enter;

use super::fixture::START;
use crate::world::repository::builtin_state;
use crate::world::types::WorldState;
use crate::world::usecase::dungeon::foes;
use crate::world::usecase::effective;
use crate::world::usecase::engage::setup::prepare;

/// 시드 수 (전투마다 다른 시드).
const RUNS: u64 = 400;

/// 주점 후보 (`catalog/seed/taverns.json` 의 `gate_tavern`): 이름, 능력치.
const MERCENARIES: [(&str, [u32; 6]); 3] = [
    ("방패병", [80, 0, 6, 8, 4, 2]),
    ("약탈병", [60, 0, 11, 3, 5, 3]),
    ("척후병", [55, 0, 7, 3, 9, 8]),
];

/// 보스 방 직전의 월드: 레벨·HP 가득, 부대를 채우고 보스 방 조우를 올린다.
fn boss_room(level: u32, mercenaries: usize) -> WorldState {
    let mut state = builtin_state().unwrap();
    state.character.level = level;
    state.army.set_level(level);
    let dungeon = state.catalog.dungeons[0].clone();
    enter(&mut state.character, &dungeon, 1, true, GameTime(START)).unwrap();
    let run = state.character.dungeon_run.as_mut().unwrap();
    run.current_room = RoomId::new("room_6");
    run.room_resolved = false;
    state.character.hp = effective::stats(&state).max_hp;
    state.character.mp = effective::stats(&state).max_mp;
    for (index, (name, [hp, mp, attack, defense, accuracy, evasion])) in
        MERCENARIES.iter().take(mercenaries).enumerate()
    {
        let stats = Attributes {
            max_hp: *hp,
            max_mp: *mp,
            attack: *attack,
            defense: *defense,
            accuracy: *accuracy,
            evasion: *evasion,
        };
        let unit = Unit {
            id: EntityId(900 + index as u64),
            name: (*name).to_owned(),
            kind: UnitKind::Mercenary,
            stats,
            hp: stats.max_hp,
            status: UnitStatus::Ready,
            growth: Default::default(),
            upkeep: Default::default(),
            sheet: Default::default(),
        };
        state.army.try_add(unit).unwrap();
    }
    state.encounter = Some(Encounter {
        id: EntityId(10_000),
        species: MonsterSpeciesId::new("mine_overseer"),
        name: "우두머리 광산 감독관".to_owned(),
        tameable: false,
        count: 2,
        depth: 0,
        level: 1,
    });
    state
}

/// 보스 전투 하나: 결과와 걸린 틱.
fn fight_once(level: u32, mercenaries: usize, seed: u64) -> (BattleResult, u32) {
    let mut state = boss_room(level, mercenaries);
    let mut request = prepare(&mut state).unwrap();
    request.setup.seed = seed;
    let log = [(1, BattleCommand::Autopilot { on: true })];
    let (battle, ticks) = replay(request.setup, &log).unwrap();
    let last = ticks.last().unwrap();
    let end = BattleEndInfo::from_tick(battle.battle_id, last, battle.tamed()).unwrap();
    (end.result, u32::try_from(ticks.len()).unwrap_or(u32::MAX))
}

#[test]
#[ignore = "측정용: 소유자 결정 자료 (SRV-163)"]
fn boss_win_rate_of_level_5_and_6_with_a_starter_army() {
    println!("보스 승률: 광산 감독관(+늑대), 자동 조종, 물약 없음, {RUNS}회");
    for level in [5, 6] {
        for mercenaries in 0..=MERCENARIES.len() {
            let base = boss_room(level, mercenaries);
            if mercenaries == 0 {
                let me = effective::stats(&base);
                let foes = foes(&base).unwrap();
                let boss = &foes[0];
                println!(
                    "레벨 {level}: 플레이어 HP {} 공격 {} 방어 {} / 보스 레벨 {} HP {} 공격 {} 방어 {} (+늑대 레벨 {})",
                    me.max_hp,
                    me.attack,
                    me.defense,
                    boss.level,
                    boss.species.stats.max_hp,
                    boss.species.stats.attack,
                    boss.species.stats.defense,
                    foes[1].level,
                );
            }
            let (mut wins, mut defeats, mut fled, mut draws, mut ticks) =
                (0u64, 0u64, 0u64, 0u64, 0u64);
            for seed in 0..RUNS {
                let (result, took) = fight_once(level, mercenaries, seed);
                ticks += u64::from(took);
                match result {
                    BattleResult::Victory { .. } => wins += 1,
                    BattleResult::Defeat { .. } => defeats += 1,
                    BattleResult::Fled => fled += 1,
                    BattleResult::Draw => draws += 1,
                }
            }
            println!(
                "  레벨 {level} + 용병 {mercenaries}명: 승리 {:.1}% 패배 {:.1}% 도주 {:.1}% 무승부 {:.1}% 평균 {:.0}틱",
                wins as f64 * 100.0 / RUNS as f64,
                defeats as f64 * 100.0 / RUNS as f64,
                fled as f64 * 100.0 / RUNS as f64,
                draws as f64 * 100.0 / RUNS as f64,
                ticks as f64 / RUNS as f64,
            );
            assert_eq!(wins + defeats + fled + draws, RUNS);
        }
    }
}
