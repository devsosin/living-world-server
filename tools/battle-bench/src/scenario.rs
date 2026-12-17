//! 시나리오: `AvB` 이름, 고정 스탯의 참가자, 큰 전투용 블록 배치.

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::unit::Tactic;
use living_world_rules::battle::{
    Ability, BattleId, BattleParticipant, BattleSetup, BattleState, Bounty, Side, Vec2,
};

/// 이 수 이상이면 기본 맵(48×32)이 좁아 블록 배치로 바꾼다.
const BLOCK_LAYOUT_FROM: usize = 100;
/// 블록 배치: 맵 높이, 줄·열 간격, 양 진영 사이 빈 거리, 맵 가장자리 여백 (단위).
const BLOCK_HEIGHT: f64 = 80.0;
const BLOCK_ROW_GAP: f64 = 2.0;
const BLOCK_COL_GAP: f64 = 1.6;
const BLOCK_FRONT_GAP: f64 = 10.0;
const BLOCK_MARGIN: f64 = 6.0;
/// 큰 전투는 틱 상한을 늘려 끝까지 본다 (30초 상한으로는 접전 전에 잘린다).
const BENCH_MAX_TICKS: u32 = 400;
/// 벤치 플레이어 캐릭터의 HP.
const PLAYER_HP: u32 = 1_000_000;
/// 고정 시드.
const SEED: u64 = 0x5eed_1000;

/// `아군 수 v 적 수`.
pub struct Scenario {
    pub name: String,
    pub allied: usize,
    pub hostile: usize,
}

pub fn parse(name: &str) -> Option<Scenario> {
    let (a, h) = name.split_once('v')?;
    let (allied, hostile) = (a.parse().ok()?, h.parse().ok()?);
    (allied > 0 && hostile > 0).then(|| Scenario {
        name: name.to_owned(),
        allied,
        hostile,
    })
}

/// 아군 첫 유닛이 플레이어 캐릭터. 능력치·전술은 ID 로 정해 고정한다.
pub fn build(scenario: &Scenario) -> BattleSetup {
    let mut participants = Vec::new();
    for i in 0..scenario.allied {
        participants.push(participant(1 + i as u64, Side::Allied, i == 0));
    }
    for i in 0..scenario.hostile {
        participants.push(participant(1_000_001 + i as u64, Side::Hostile, false));
    }
    let mut setup = BattleSetup::new(BattleId(1), SEED, participants);
    setup.config.max_ticks = BENCH_MAX_TICKS;
    // 적 절반은 카탈로그 스킬(강타·방패)을, 아군 일부는 고유 스킬(돌진·무리 사냥)을 가진다.
    for i in 0..scenario.hostile {
        let id = EntityId(1_000_001 + i as u64);
        match i % 4 {
            0 => setup
                .unit_skills
                .push((id, vec![Ability::PowerStrike, Ability::Guard])),
            1 => setup.unit_skills.push((id, vec![Ability::AimedShot])),
            _ => {}
        }
    }
    for i in 1..scenario.allied {
        let id = EntityId(1 + i as u64);
        match i % 3 {
            0 => setup.unit_skills.push((id, vec![Ability::Charge])),
            1 => setup.unit_skills.push((id, vec![Ability::PackHunt])),
            _ => {}
        }
    }
    setup
}

fn participant(id: u64, side: Side, player: bool) -> BattleParticipant {
    let roll = id.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 56;
    let stats = Attributes {
        // 플레이어가 쓰러지면 전투가 끝나므로 벤치에서는 사실상 쓰러지지 않게 한다.
        max_hp: if player {
            PLAYER_HP
        } else {
            60 + (roll % 40) as u32
        },
        max_mp: 30,
        attack: 9 + (roll % 5) as u32,
        defense: 2 + (roll % 3) as u32,
        accuracy: 5 + (roll % 10) as u32,
        evasion: (roll % 8) as u32,
    };
    BattleParticipant {
        id: EntityId(id),
        side,
        is_player_character: player,
        stats,
        hp: stats.max_hp,
        mp: stats.max_mp,
        tactic: match roll % 3 {
            0 => Tactic::Attack,
            1 => Tactic::Balanced,
            _ => Tactic::Retreat,
        },
        tame: None,
        taming_skill: 0,
        bounty: Bounty::default(),
    }
}

/// 큰 전투는 기본 배치가 맵 밖으로 줄지어 서므로 두 진영을 마주 보는 블록으로 다시 놓는다
/// (진형·배치는 이번 범위가 아니다: 정면 교전이 곧바로 일어나는 가장 나쁜 밀도를 만든다).
pub fn spread(state: &mut BattleState, scenario: &Scenario) {
    if scenario.allied.max(scenario.hostile) < BLOCK_LAYOUT_FROM {
        return;
    }
    let rows = ((BLOCK_HEIGHT - 2.0 * BLOCK_MARGIN) / BLOCK_ROW_GAP) as usize;
    let side_width = |count: usize| count.div_ceil(rows) as f64 * BLOCK_COL_GAP;
    let widest = side_width(scenario.allied.max(scenario.hostile));
    let width = 2.0 * (BLOCK_MARGIN + widest) + BLOCK_FRONT_GAP;
    state.config.map_width = width;
    state.config.map_height = BLOCK_HEIGHT;
    let (mut allied, mut hostile) = (0usize, 0usize);
    for unit in &mut state.units {
        let (index, inward_from) = match unit.side {
            Side::Allied => (&mut allied, BLOCK_MARGIN + widest),
            Side::Hostile => (&mut hostile, width - BLOCK_MARGIN - widest),
        };
        let (col, row) = (*index / rows, *index % rows);
        *index += 1;
        // 전선(가운데)에서 바깥쪽으로 열이 쌓인다.
        let x = match unit.side {
            Side::Allied => inward_from - BLOCK_COL_GAP * (col + 1) as f64,
            Side::Hostile => inward_from + BLOCK_COL_GAP * (col + 1) as f64,
        };
        unit.position = Vec2::new(x, BLOCK_MARGIN + BLOCK_ROW_GAP * row as f64);
    }
}
