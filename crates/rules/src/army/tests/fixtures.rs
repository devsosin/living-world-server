//! 부대 테스트 공용 조립 함수.

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::monster::MonsterSpecies;
use living_world_domain::unit::{Army, Unit, UnitKind, UnitStatus};

use crate::army::enlist;
use crate::capture::TamedMonster;

pub(super) fn stats(max_hp: u32) -> Attributes {
    Attributes {
        max_hp,
        max_mp: 0,
        attack: 5,
        defense: 2,
        accuracy: 3,
        evasion: 1,
    }
}

pub(super) fn wolf() -> MonsterSpecies {
    MonsterSpecies {
        id: MonsterSpeciesId::new("wolf"),
        name: "늑대".to_owned(),
        capturable: true,
        base_capture_rate: 0.3,
        capture_resistance: 0.0,
        stats: stats(30),
        exp_reward: 10,
        gold_reward: 5,
        growth: None,
        base_stats: None,
        growth_milli: None,
        pack: None,
        speed_percent: None,
        timidity: None,
        skills: Vec::new(),
        leader_skills: Vec::new(),
    }
}

pub(super) fn unit(id: u64) -> Unit {
    Unit {
        id: EntityId(id),
        name: format!("unit-{id}"),
        kind: UnitKind::CapturedMonster {
            species: MonsterSpeciesId::new("wolf"),
        },
        stats: stats(30),
        hp: 30,
        status: UnitStatus::Ready,
        growth: Default::default(),
        upkeep: Default::default(),
        sheet: Default::default(),
    }
}

pub(super) fn tamed(id: u64, hp: u32) -> TamedMonster {
    TamedMonster {
        id: EntityId(id),
        species: Some(MonsterSpeciesId::new("wolf")),
        stats: stats(30),
        hp,
        tick: 7,
        variant: None,
        tamer: None,
    }
}

/// 유닛 ID `1..=count` 로 채운 부대.
pub(super) fn army_of(count: u64) -> Army {
    (1..=count).fold(Army::empty(), |army, id| enlist(&army, unit(id)).unwrap())
}
