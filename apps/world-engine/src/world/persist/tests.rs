mod characters;
mod events;
mod scenario;
mod war;

use std::collections::BTreeMap;

use living_world_domain::EntityId;
use living_world_domain::ids::NpcId;
use living_world_domain::ids::TrailId;
use living_world_domain::stats::derive;
use living_world_domain::time::GameTime;
use living_world_protocol::{CatchUpReason, EventBody, EventSeq, StateVersion, WorldEvent};
use living_world_rules::battle::{BattleId, RewardLedger};
use living_world_rules::capture::TameLedger;
use living_world_rules::random::{RandomSource, SeededRandom};
use living_world_storage::{CharacterEvent, PersistedWorld};

use super::doc::{self, capture, character_ids, same_state};
use super::errors::PersistError;
use crate::clock::ClockReading;
use crate::world::repository::builtin_state;
use crate::world::scheduler::JobKind;
use crate::world::types::WorldState;
use crate::world::usecase::reconcile_offers;

const NOW: ClockReading = ClockReading {
    game_time: GameTime(5_000),
    time_scale: 6.0,
    server_time_ms: 123,
};

/// 기본 캐릭터(번호가 가장 작은 캐릭터)의 이벤트만 넘겨 되살린다 (시험 대부분은 캐릭터 한 명이다).
fn restore(
    base: WorldState,
    saved: &PersistedWorld,
    events: Vec<WorldEvent>,
) -> Result<WorldState, PersistError> {
    let primary = character_ids(saved)?[0];
    doc::restore(base, saved, BTreeMap::from([(primary, events)]))
}

/// 이벤트들을 한 캐릭터의 기록으로 묶어 저장소에 넣을 모양으로 만든다.
fn own(character_id: u64, events: Vec<WorldEvent>) -> Vec<CharacterEvent> {
    events
        .into_iter()
        .map(|event| CharacterEvent {
            character_id,
            event,
        })
        .collect()
}

fn base() -> WorldState {
    builtin_state().unwrap()
}

fn changed() -> WorldState {
    let mut state = base();
    state.state_version = StateVersion(9);
    state.last_job = 4;
    state.last_entity = 1_000_007;
    state.rng = SeededRandom::new(99);
    state.rng.next_unit();
    state.jobs.schedule(GameTime(7_000), JobKind::MoveArrival);
    state
        .jobs
        .schedule(GameTime(6_000), JobKind::EncounterCheck);
    state.encounter_cooldown_until = Some(GameTime(8_000));
    state.roamers[0].respawn_at = Some(GameTime(9_000));
    state.events.append(
        state.state_version,
        "도착".into(),
        EventBody::MoveCompleted {
            location: None,
            point: None,
        },
    );
    state
}

/// 저장본의 활성 캐릭터 개인 상태 문서 (옛 저장본 시험이 필드를 지우거나 고친다).
fn personal(saved: &mut living_world_storage::PersistedWorld) -> &mut serde_json::Value {
    &mut saved.characters[0].doc
}

/// 옛 저장본(`map_revision` 없음)으로 만든다.
fn legacy(state: &WorldState) -> living_world_storage::PersistedWorld {
    let mut saved = capture(state, NOW).unwrap();
    saved.state.as_object_mut().unwrap().remove("map_revision");
    saved
}

#[test]
fn capture_then_restore_gives_the_same_mutable_state() {
    let state = changed();
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, state.events.since(EventSeq(0))).unwrap();
    assert_eq!(restored.state_version, state.state_version);
    assert_eq!(restored.last_job, 4);
    assert_eq!(restored.last_entity, 1_000_007);
    assert_eq!(
        restored.encounter_cooldown_until,
        state.encounter_cooldown_until
    );
    assert_eq!(restored.roamers, state.roamers);
    assert_eq!(restored.jobs.entries(), state.jobs.entries());
    assert_eq!(restored.jobs.registered(), state.jobs.registered());
    assert_eq!(restored.events.last_seq(), state.events.last_seq());
    let (mut a, mut b) = (state.rng.clone(), restored.rng);
    assert_eq!(a.next_unit().to_bits(), b.next_unit().to_bits());
}

#[test]
fn trail_progress_and_discovered_places_survive_a_restart() {
    use living_world_domain::character::TrailProgress;
    use living_world_domain::ids::{LocationId, TrailId};

    let mut state = changed();
    state.character.trail_progress.push(TrailProgress {
        trail: TrailId::new("trail_mine"),
        clues: 3,
        last_investigated_at: GameTime(4_000),
    });
    state
        .character
        .discovered_places
        .push(LocationId::new("hidden_abandoned_mine"));
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(
        restored.character.trail_progress,
        state.character.trail_progress
    );
    assert_eq!(
        restored.character.discovered_places,
        state.character.discovered_places
    );
}

#[test]
fn restored_jobs_pop_in_due_order() {
    let state = changed();
    let saved = capture(&state, NOW).unwrap();
    let mut restored = restore(base(), &saved, Vec::new()).unwrap();
    let mut popped = Vec::new();
    while let Some(job) = restored.jobs.pop_due(GameTime(10_000)) {
        popped.push((job.due, job.kind));
    }
    assert_eq!(
        popped,
        [
            (GameTime(0), JobKind::NearbyRefresh),
            (GameTime(6_000), JobKind::EncounterCheck),
            (GameTime(7_000), JobKind::MoveArrival),
        ]
    );
}

#[test]
fn ledgers_survive_the_round_trip() {
    let mut state = base();
    state.rewards = RewardLedger::from_paid([BattleId(3), BattleId(1)]);
    state.tames = TameLedger::from_issued([EntityId(8)]);
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.rewards.paid(), [BattleId(1), BattleId(3)]);
    assert_eq!(restored.tames.issued(), [EntityId(8)]);
}

#[test]
fn class_weapon_choice_and_skill_progress_survive_a_restart() {
    use living_world_domain::character::{Job, WeaponProficiency};
    use living_world_domain::ids::SkillId;
    use living_world_domain::item::WeaponType;
    let mut state = base();
    state.character.job = Job::Merchant;
    state.character.class_base = Some(Job::Mage);
    state.character.starting_weapon_chosen = true;
    state.character.discover_skill(SkillId::new("guard"));
    state.character.skill_progress.last_mut().unwrap().counter = 12;
    state.character.weapon_proficiency.push(WeaponProficiency {
        weapon_type: WeaponType::Staff,
        counter: 31,
    });
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.character, state.character);
    let table = Job::Mage.growth();
    assert_eq!(
        restored.character.base_stats(3),
        derive(table.at_level(3).plus(state.character.allocated), None)
    );
}

#[test]
fn a_phase1_save_restores_its_skills_as_discovered() {
    use living_world_domain::ids::SkillId;
    let mut state = base();
    state.character.skills = ["fireball", "guard", "taming"].map(SkillId::new).to_vec();
    state.character.skill_progress.clear();
    state.character.taming = 3;
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    for id in ["fireball", "guard", "taming"] {
        assert!(restored.character.has_skill(&SkillId::new(id)), "{id}");
    }
    assert_eq!(
        restored.character.mastery_of(&SkillId::new("taming")),
        Some(3)
    );
    // 이미 이전된 저장본을 다시 읽어도 그대로다.
    let again = capture(&restored, NOW).unwrap();
    let twice = restore(base(), &again, Vec::new()).unwrap();
    assert_eq!(
        twice.character.skill_progress,
        restored.character.skill_progress
    );
}

#[test]
fn pending_loot_survives_a_restart_and_old_saves_load_without_it() {
    use living_world_domain::ids::ItemId;
    use living_world_domain::item::PendingLoot;
    let mut state = base();
    state.pending_loot.push(PendingLoot {
        item: ItemId::new("bone"),
        count: 7,
        gained_seq: 12,
    });
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.pending_loot, state.pending_loot);
    // 보류 필드가 없던 옛 저장본은 보류 없음으로 읽는다.
    let mut old = saved.clone();
    personal(&mut old)
        .as_object_mut()
        .unwrap()
        .remove("pending_loot");
    assert!(
        restore(base(), &old, Vec::new())
            .unwrap()
            .pending_loot
            .is_empty()
    );
}

#[test]
fn a_dungeon_run_and_its_counter_survive_a_restart_and_old_saves_load_without_them() {
    use living_world_domain::character::{DungeonCooldown, DungeonRun, RunStatus};
    use living_world_domain::ids::{DungeonId, ItemId, RoomId, SkillId};
    use living_world_domain::item::ItemStack;

    let mut state = base();
    state.last_run = 3;
    state.character.dungeon_run = Some(DungeonRun {
        dungeon: DungeonId::new("abandoned_mine"),
        run_id: 3,
        current_room: RoomId::new("room_3"),
        room_resolved: true,
        cleared_rooms: vec![RoomId::new("room_1"), RoomId::new("room_3")],
        rest_used: true,
        exp_gained: 12,
        gold_gained: 3,
        items_gained: vec![ItemStack {
            item: ItemId::new("bone"),
            count: 2,
        }],
        mastery_at_entry: vec![(SkillId::new("scouting"), 1)],
        retry_after: None,
        status: RunStatus::Active,
    });
    state.character.dungeon_cooldowns.push(DungeonCooldown {
        dungeon: DungeonId::new("swamp_cave"),
        until: GameTime(90_000),
    });
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.last_run, 3);
    assert_eq!(restored.character.dungeon_run, state.character.dungeon_run);
    assert_eq!(
        restored.character.dungeon_cooldowns,
        state.character.dungeon_cooldowns
    );
    // 런 번호 필드가 없던 옛 저장본은 0 으로 읽고 런 없이 연다.
    let mut old = capture(&base(), NOW).unwrap();
    personal(&mut old)
        .as_object_mut()
        .unwrap()
        .remove("last_run");
    let opened = restore(base(), &old, Vec::new()).unwrap();
    assert_eq!(opened.last_run, 0);
    assert!(opened.character.dungeon_run.is_none());
}

#[test]
fn a_battle_in_progress_is_dropped_and_the_clock_is_saved_as_stopped() {
    let mut state = changed();
    state.engaging = true;
    let saved = capture(&state, NOW).unwrap();
    assert!(!saved.clock_running);
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert!(restored.battle.is_none() && !restored.engaging && restored.encounter.is_none());
}

#[test]
fn unknown_job_kind_is_corrupt_not_a_panic() {
    let mut saved = capture(&changed(), NOW).unwrap();
    saved.jobs[0].kind = "teleport".into();
    assert!(restore(base(), &saved, Vec::new()).is_err());
}

#[test]
fn same_state_ignores_the_clock_reading() {
    let state = changed();
    let first = capture(&state, NOW).unwrap();
    let later = capture(
        &state,
        ClockReading {
            game_time: GameTime(9_999),
            server_time_ms: 777,
            ..NOW
        },
    )
    .unwrap();
    assert!(same_state(&first, &later));
}

#[test]
fn a_battle_in_progress_is_saved_as_id_and_seed_and_keeps_the_encounter() {
    use living_world_domain::EntityId;
    use living_world_protocol::{BattleId as WireBattleId, Encounter};
    let mut state = changed();
    state.battle = Some(WireBattleId(5));
    state.battle_seed = Some(777);
    state.encounter = Some(Encounter {
        id: EntityId(1_000_001),
        species: state
            .catalog
            .species
            .iter()
            .find(|s| s.id.0 == "wolf")
            .unwrap()
            .id
            .clone(),
        name: "상대".into(),
        tameable: true,
        count: 1,
        depth: 0,
        level: 1,
    });
    let saved = capture(&state, NOW).unwrap();
    assert!(!saved.clock_running);
    let restored = restore(base(), &saved, state.events.since(EventSeq(0))).unwrap();
    assert_eq!(restored.battle, Some(WireBattleId(5)));
    assert_eq!(restored.battle_seed, Some(777));
    assert_eq!(restored.encounter, state.encounter);
}

/// 전투 중에 저장된 것처럼 만든다 (전투 3번·시드 4242, 늑대 조우): 재시작하면 자동 조종으로 끝까지 다시 돌려 확정한다.
fn interrupted_battle(state: &mut WorldState) {
    use living_world_domain::EntityId;
    use living_world_protocol::{BattleId as WireBattleId, Encounter};

    state.battle = Some(WireBattleId(3));
    state.last_battle = 3;
    state.battle_seed = Some(4242);
    state.encounter = Some(Encounter {
        id: EntityId(1_000_001),
        species: state
            .catalog
            .species
            .iter()
            .find(|s| s.id.0 == "wolf")
            .unwrap()
            .id
            .clone(),
        name: state
            .catalog
            .species
            .iter()
            .find(|s| s.id.0 == "wolf")
            .unwrap()
            .name
            .clone(),
        tameable: true,
        count: 1,
        depth: 0,
        level: 1,
    });
}

#[tokio::test]
async fn a_restart_during_a_battle_finishes_it_before_catching_up() {
    use std::sync::Arc;

    use living_world_storage::{MemoryStorage, WorldStorage};

    use crate::boot::persisted;
    use crate::clock::ManualTime;
    use crate::world::DEV_WORLD_ID;

    let mut state = base();
    interrupted_battle(&mut state);
    let saved = capture(&state, NOW).unwrap();
    let storage: Arc<dyn WorldStorage> = Arc::new(MemoryStorage::new());
    storage.commit(DEV_WORLD_ID, &[], &saved).await.unwrap();

    let time = Arc::new(ManualTime::new());
    let app = persisted(Arc::clone(&storage), time, 6.0, Some(7))
        .await
        .unwrap();
    let (ended, battle, encounter) = app
        .world(DEV_WORLD_ID)
        .unwrap()
        .run(|world| {
            let ended = world
                .events
                .since(EventSeq(0))
                .iter()
                .filter(|event| matches!(event.body, EventBody::BattleEnded(_)))
                .count();
            (ended, world.battle, world.encounter.clone())
        })
        .await
        .unwrap();
    assert_eq!((ended, battle, encounter), (1, None, None));
    // 끊긴 전투의 결과가 요약의 하이라이트로 남는다.
    let summary = app
        .world(DEV_WORLD_ID)
        .unwrap()
        .run(|world| {
            world
                .events
                .since(EventSeq(0))
                .into_iter()
                .find_map(|event| match event.body {
                    EventBody::CatchUpCompleted(summary) => Some(summary),
                    _ => None,
                })
        })
        .await
        .unwrap()
        .expect("재시작 요약이 있다");
    assert_eq!(summary.reason, CatchUpReason::Restart);
    assert!(summary.highlights.iter().any(|h| h.seq.is_some()));
    // 끝난 전투의 이벤트가 저장소에도 쓰였다 (따라잡기 전에 이미 저장소에 있던 순번 뒤부터).
    app.close_persistence().await;
    let primary = saved.characters[0].character_id;
    let stored = storage
        .recent_events(DEV_WORLD_ID, primary, 50)
        .await
        .unwrap();
    assert!(
        stored
            .iter()
            .any(|event| matches!(event.body, EventBody::BattleEnded(_)))
    );
}

#[test]
fn politics_survive_the_round_trip_and_continue_identically() {
    use crate::world::faction::{TICK_SECONDS, tick};
    const START: u64 = 63_189_600;
    let mut state = base();
    for n in 1..=30 {
        tick(&mut state, GameTime(START + n * TICK_SECONDS));
    }
    let saved = capture(&state, NOW).unwrap();
    assert_eq!(saved.factions.len(), 3);
    assert_eq!(saved.territories.len(), 5);
    assert_eq!(saved.incidents.len(), state.politics.events.len());
    let mut restored = restore(base(), &saved, state.events.since(EventSeq(0))).unwrap();
    assert_eq!(restored.politics.factions, state.politics.factions);
    assert_eq!(restored.politics.territories, state.politics.territories);
    assert_eq!(restored.politics.events, state.politics.events);
    assert_eq!(restored.politics.last_event, state.politics.last_event);
    // 이어서 돌려도 같은 결과다 (세력 난수 상태까지 복원됐다).
    for n in 31..=40 {
        tick(&mut state, GameTime(START + n * TICK_SECONDS));
        tick(&mut restored, GameTime(START + n * TICK_SECONDS));
    }
    assert_eq!(restored.politics.factions, state.politics.factions);
    assert_eq!(restored.politics.events, state.politics.events);
}

#[test]
fn a_save_from_before_factions_keeps_the_starting_world_and_gets_a_tick() {
    let state = base();
    let mut saved = capture(&state, NOW).unwrap();
    saved.factions.clear();
    saved.territories.clear();
    saved.incidents.clear();
    saved.jobs.retain(|job| job.kind != "faction_tick");
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.politics.factions, base().politics.factions);
    assert!(
        restored
            .jobs
            .entries()
            .iter()
            .any(|job| job.kind == JobKind::FactionTick)
    );
}

#[test]
fn run_timeline_stamina_and_mode_switch_job_survive_a_restart() {
    use living_world_domain::character::Stamina;
    use living_world_domain::map::MapPoint;
    use living_world_rules::movement::{MovementMode, plan_free_move};
    use living_world_rules::state::Engagement;

    let mut state = base();
    state.character.stamina = Some(Stamina {
        current: 12,
        max: 100,
    });
    state.stamina_mark = GameTime(4_000);
    let target = MapPoint { x: 50.0, y: 66.0 };
    let travel = plan_free_move(
        &state.map,
        &state.character,
        Engagement::Free,
        target,
        MovementMode::Run,
        GameTime(5_000),
    )
    .unwrap();
    let (switch_at, _) = travel.next_mode_switch(GameTime(5_000)).unwrap();
    state.jobs.schedule(switch_at, JobKind::ModeSwitch);
    state.travel = Some(travel.clone());
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.travel, Some(travel));
    assert_eq!(restored.stamina_mark, GameTime(4_000));
    assert_eq!(restored.character.stamina, state.character.stamina);
    assert!(
        restored
            .jobs
            .entries()
            .iter()
            .any(|job| job.kind == JobKind::ModeSwitch && job.due == switch_at)
    );
}

#[test]
fn a_save_from_before_stamina_loads_with_the_saved_time_as_the_mark() {
    let state = base();
    let mut saved = capture(&state, NOW).unwrap();
    personal(&mut saved)
        .as_object_mut()
        .unwrap()
        .remove("stamina_mark");
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.stamina_mark, GameTime(NOW.game_time.0));
}

#[test]
fn a_rest_and_the_vitals_mark_survive_a_restart_and_old_saves_load_without_them() {
    use living_world_rules::recovery::{RestPlace, RestState};

    let mut state = base();
    let rest = RestState {
        place: RestPlace::Field,
        started_at: GameTime(1_000),
        full_at: GameTime(3_000),
        start_hp_percent: 100,
    };
    state.rest = Some(rest);
    state.vitals_mark = GameTime(1_000);
    state.jobs.schedule(rest.full_at, JobKind::RestEnd);
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.rest, Some(rest));
    assert_eq!(restored.vitals_mark, GameTime(1_000));
    assert!(
        restored
            .jobs
            .entries()
            .iter()
            .any(|job| job.kind == JobKind::RestEnd)
    );

    let mut old = saved;
    let doc = personal(&mut old).as_object_mut().unwrap();
    doc.remove("rest");
    doc.remove("vitals_mark");
    let restored = restore(base(), &old, Vec::new()).unwrap();
    assert_eq!(restored.rest, None);
    assert_eq!(restored.vitals_mark, GameTime(NOW.game_time.0));
}

#[test]
fn a_paused_move_survives_a_restart_and_old_saves_load_without_it() {
    use living_world_domain::map::MapPoint;
    use living_world_rules::movement::{MovementMode, PauseReason, ResumeMove};

    let mut state = base();
    let resume = ResumeMove {
        target: MapPoint { x: 30.0, y: 60.0 },
        destination: None,
        route: None,
        mode: MovementMode::Run,
        continue_after_battle: true,
        paused: Some(PauseReason::LowHp),
    };
    state.resume = Some(resume.clone());
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.resume, Some(resume));

    let mut old = saved;
    personal(&mut old).as_object_mut().unwrap().remove("resume");
    assert_eq!(restore(base(), &old, Vec::new()).unwrap().resume, None);
}

#[test]
fn unit_hp_during_a_rest_survives_a_restart_and_keeps_recovering_from_the_mark() {
    use living_world_domain::EntityId;
    use living_world_domain::attributes::Attributes;
    use living_world_domain::unit::{Unit, UnitKind, UnitStatus};
    use living_world_rules::recovery::{RestPlace, RestState, unit_vitals, vitals_after};

    let mut state = base();
    state
        .army
        .try_add(Unit {
            id: EntityId(1),
            name: "늑대".to_owned(),
            kind: UnitKind::Mercenary,
            stats: Attributes {
                max_hp: 30,
                max_mp: 0,
                attack: 1,
                defense: 1,
                accuracy: 1,
                evasion: 1,
            },
            hp: 0,
            status: UnitStatus::Injured,
            growth: Default::default(),
            upkeep: Default::default(),
            sheet: Default::default(),
        })
        .unwrap();
    let rest = RestState {
        place: RestPlace::Settlement,
        started_at: GameTime(1_000),
        full_at: GameTime(2_200),
        start_hp_percent: 100,
    };
    state.rest = Some(rest);
    state.vitals_mark = GameTime(1_000);
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    let unit = &restored.army.units()[0];
    assert_eq!((unit.hp, unit.status), (0, UnitStatus::Injured));
    // 저장 값은 마크 시점 값이고, 재시작 뒤에도 시간으로 이어서 회복한다 (600 초 = 10 분 × 1.5).
    let base = unit_vitals(unit.hp, unit.stats.max_hp);
    let after = |seconds| vitals_after(base, rest.place.permille(), seconds).hp;
    assert_eq!(after(600), 15);
    assert_eq!(after(1_200), 30);
}

#[test]
fn a_save_standing_at_the_old_orc_camp_stays_put_as_a_point_after_the_map_move() {
    use living_world_domain::ids::LocationId;
    use living_world_domain::map::MapPoint;
    use living_world_domain::time::Position;
    let mut state = base();
    state.character.position = Position::AtNode {
        location: LocationId::new("redfang_camp"),
    };
    let restored = restore(base(), &legacy(&state), Vec::new()).unwrap();
    assert_eq!(
        restored.character.position,
        Position::AtPoint {
            point: MapPoint { x: 34.0, y: 52.0 }
        }
    );
    // 새 지도에서 야영지는 북쪽 구릉이다.
    let camp = restored
        .map
        .locations
        .iter()
        .find(|l| l.id.0 == "redfang_camp")
        .unwrap();
    assert_eq!((camp.point.x, camp.point.y), (62.0, 18.0));
}

#[test]
fn a_save_on_a_moved_route_returns_to_the_leg_start_and_drops_the_stale_travel() {
    use living_world_domain::ids::{LocationId, RouteId};
    use living_world_domain::map::MapPoint;
    use living_world_domain::time::Position;
    let mut state = base();
    state.character.position = Position::StoppedOnRoute {
        route: RouteId::new("gorge_redfang_camp"),
        from: LocationId::new("gray_gorge"),
        to: LocationId::new("redfang_camp"),
        traveled_seconds: 600,
    };
    let restored = restore(base(), &legacy(&state), Vec::new()).unwrap();
    assert_eq!(
        restored.character.position,
        Position::AtPoint {
            point: MapPoint { x: 32.0, y: 55.0 }
        }
    );
    assert!(restored.travel.is_none() && restored.resume.is_none());
}

#[test]
fn a_current_save_at_the_moved_places_is_not_relocated_and_other_positions_are_untouched() {
    use living_world_domain::ids::LocationId;
    use living_world_domain::time::Position;
    let mut state = base();
    state.character.position = Position::AtNode {
        location: LocationId::new("gray_gorge"),
    };
    let restored = restore(base(), &capture(&state, NOW).unwrap(), Vec::new()).unwrap();
    assert_eq!(restored.character.position, state.character.position);
    let mut gate = base();
    gate.character.position = Position::AtNode {
        location: LocationId::new("gate"),
    };
    let restored = restore(base(), &legacy(&gate), Vec::new()).unwrap();
    assert_eq!(restored.character.position, gate.character.position);
}

#[test]
fn a_save_from_before_upkeep_gets_the_next_midnight_job() {
    let state = base();
    let mut saved = capture(&state, NOW).unwrap();
    saved.jobs.retain(|job| job.kind != "upkeep_tick");
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    let ticks: Vec<_> = restored
        .jobs
        .entries()
        .into_iter()
        .filter(|job| job.kind == JobKind::UpkeepTick)
        .collect();
    assert_eq!(ticks.len(), 1);
    assert_eq!(ticks[0].due.0 % 86_400, 0);
    assert!(ticks[0].due.0 > saved.game_time);
}

#[test]
fn the_exploration_gauge_survives_a_restart_and_old_saves_get_a_tick_job() {
    let mut state = base();
    {
        let chain = state
            .character
            .exploration
            .entry_mut(&TrailId::new("trail_mine"));
        chain.gauge = 3;
    }
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.character.exploration, state.character.exploration);
    let mut old = capture(&state, NOW).unwrap();
    old.jobs.retain(|job| job.kind != "exploration_tick");
    let restored = restore(base(), &old, Vec::new()).unwrap();
    let ticks = restored
        .jobs
        .entries()
        .into_iter()
        .filter(|job| job.kind == JobKind::ExplorationTick)
        .count();
    assert_eq!(ticks, 1);
}

#[test]
fn a_variant_unit_and_the_contact_survive_a_restart_and_old_saves_read_as_normal() {
    use living_world_domain::monster::{Rarity, StatRolls, TraitInfo, Variant};
    use living_world_domain::roamer::RoamerId;
    use living_world_domain::unit::{Unit, UnitGrowth, UnitKind, UnitStatus};

    let variant = Variant {
        rarity: Some(Rarity::Rare),
        title: Some("철갑 멧돼지".into()),
        traits: vec![TraitInfo {
            id: "thick_hide".into(),
            name: "두꺼운 가죽".into(),
            description: "방어가 22% 높다.".into(),
        }],
        stat_rolls: Some(StatRolls {
            max_hp: 3,
            attack: -2,
            defense: 8,
            accuracy: 0,
            evasion: -8,
        }),
    };
    let mut state = base();
    let stats = state.catalog.species[0].stats;
    state
        .army
        .try_add(Unit {
            id: EntityId(77),
            name: "숲멧돼지".into(),
            kind: UnitKind::CapturedMonster {
                species: state.catalog.species[0].id.clone(),
            },
            stats,
            hp: stats.max_hp,
            status: UnitStatus::Ready,
            growth: UnitGrowth {
                variant: Some(variant.clone()),
                ..UnitGrowth::fresh()
            },
            upkeep: Default::default(),
            sheet: Default::default(),
        })
        .unwrap();
    state.contact = Some(RoamerId(4));
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.contact, Some(RoamerId(4)));
    assert_eq!(
        restored.army.get(EntityId(77)).unwrap().growth.variant,
        Some(variant)
    );
    // 옛 저장본: `contact` 와 `variant` 가 없으면 일반 개체이고 조우 개체 없음으로 열린다.
    let mut old = saved;
    let doc = personal(&mut old).as_object_mut().unwrap();
    doc.remove("contact");
    for unit in doc["army"]["units"].as_array_mut().unwrap() {
        unit.as_object_mut().unwrap().remove("variant");
    }
    let reopened = restore(base(), &old, Vec::new()).unwrap();
    assert_eq!(reopened.contact, None);
    assert!(
        reopened
            .army
            .get(EntityId(77))
            .unwrap()
            .growth
            .variant
            .is_none()
    );
}

#[test]
fn a_formation_survives_a_restart_and_old_saves_open_without_one() {
    use living_world_domain::unit::FormationCell;
    let mut state = base();
    state.formation = vec![
        FormationCell {
            unit_id: state.character.id,
            col: 2,
            row: 3,
        },
        FormationCell {
            unit_id: EntityId(1_000_001),
            col: 4,
            row: 6,
        },
    ];
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.formation, state.formation);
    // 진형 필드가 없던 옛 저장본은 진형 없음(자동 배치)으로 그대로 열린다.
    let mut old = saved;
    personal(&mut old)
        .as_object_mut()
        .unwrap()
        .remove("formation");
    assert!(
        restore(base(), &old, Vec::new())
            .unwrap()
            .formation
            .is_empty()
    );
}

#[test]
fn boss_kill_counters_survive_a_restart_and_old_saves_load_without_them() {
    use living_world_domain::ids::DungeonId;

    let mut state = base();
    let mine = DungeonId::new("abandoned_mine");
    state.character.record_boss_kill(&mine);
    state.character.record_boss_kill(&mine);
    state
        .character
        .record_boss_kill(&DungeonId::new("swamp_cave"));
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.character.boss_kills_of(&mine), 2);
    assert_eq!(
        restored
            .character
            .boss_kills_of(&DungeonId::new("swamp_cave")),
        1
    );
    assert_eq!(restored.character.boss_kills, state.character.boss_kills);
    // 처치 횟수가 없던 옛 저장본은 처치 0 으로 읽는다 (첫 처치 보너스가 남는다).
    let mut old = capture(&base(), NOW).unwrap();
    personal(&mut old)["character"]
        .as_object_mut()
        .unwrap()
        .remove("boss_kills");
    let opened = restore(base(), &old, Vec::new()).unwrap();
    assert_eq!(opened.character.boss_kills_of(&mine), 0);
}

mod catch_up_plan {
    use living_world_domain::time::GameTime;

    use super::super::SavedClock;
    use super::super::catch_up::plan;

    const WEEK: u64 = 7 * 24 * 3600;

    fn saved(running: bool) -> SavedClock {
        SavedClock {
            game_time: GameTime(1_000),
            time_scale: 6.0,
            clock_running: running,
            saved_at_ms: 10_000,
        }
    }

    #[test]
    fn offline_real_time_becomes_game_time_at_the_current_scale() {
        let plan = plan(saved(true), 10_000 + 600_000, 6.0);
        assert_eq!(plan.offline_real_ms, 600_000);
        assert_eq!(plan.game_seconds, 3_600);
        assert_eq!(plan.start, GameTime(4_600));
        assert!(!plan.capped);
    }

    #[test]
    fn game_time_is_capped_at_seven_days() {
        let plan = plan(saved(true), 10_000 + 90 * 24 * 3_600_000, 6.0);
        assert_eq!(plan.game_seconds, WEEK);
        assert_eq!(plan.start, GameTime(1_000 + WEEK));
        assert!(plan.capped);
    }

    #[test]
    fn a_clock_saved_while_stopped_does_not_advance() {
        let plan = plan(saved(false), 10_000 + 600_000, 6.0);
        assert_eq!(plan.start, GameTime(1_000));
        assert!(!plan.capped);
    }

    #[test]
    fn a_wall_clock_that_went_backwards_does_not_rewind_the_world() {
        assert_eq!(plan(saved(true), 5, 6.0).start, GameTime(1_000));
    }
}

/// 도감 발견 기록 (SRV-129): 이벤트에서 기록하고, 같은 발견은 개정 번호를 올리지 않고, 저장·복원을 거쳐도 같다.
mod codex {
    use living_world_domain::EntityId as WireEntity;
    use living_world_domain::character::codex_table;
    use living_world_domain::ids::{MonsterSpeciesId, SkillId};
    use living_world_protocol::{Encounter, EventBody, EventSeq};
    use serde_json::Value;

    use super::*;

    fn encounter(species: &str) -> EventBody {
        EventBody::EncounterStarted {
            encounter: Encounter {
                id: WireEntity(7),
                species: MonsterSpeciesId::new(species),
                name: species.into(),
                tameable: true,
                count: 1,
                depth: 0,
                level: 1,
            },
            source: None,
            roamer_id: None,
            dungeon_room: None,
            npc: false,
            position: None,
            point: None,
        }
    }

    #[test]
    fn events_record_discoveries_once_and_the_rev_only_moves_on_new_entries() {
        let mut state = base();
        let start = state.codex.rev();
        state.append_event("조우".into(), encounter("wolf"));
        assert!(state.codex.contains(codex_table::SPECIES, "wolf"));
        assert_eq!(state.codex.rev(), start + 1);
        state.append_event("또 조우".into(), encounter("wolf"));
        assert_eq!(state.codex.rev(), start + 1);
        state.append_event(
            "획득".into(),
            EventBody::SkillDiscovered {
                skill: SkillId::new("guard"),
            },
        );
        assert!(state.codex.contains(codex_table::SKILLS, "guard"));
        assert_eq!(state.codex.rev(), start + 2);
        assert!(!state.codex.contains(codex_table::SPECIES, "slime"));
    }

    #[test]
    fn the_codex_survives_save_and_restore() {
        let mut state = base();
        state.append_event("조우".into(), encounter("wolf"));
        let saved = capture(&state, NOW).unwrap();
        let restored = restore(base(), &saved, state.events.since(EventSeq(0))).unwrap();
        assert_eq!(restored.codex, state.codex);
    }

    #[test]
    fn an_old_save_without_a_codex_is_backfilled_from_what_the_character_owns() {
        let mut state = base();
        state.character.skills.push(SkillId::new("fireball"));
        let mut saved = capture(&state, NOW).unwrap();
        let Value::Object(doc) = personal(&mut saved) else {
            panic!("저장 문서가 객체가 아니다");
        };
        doc.remove("codex");
        let restored = restore(base(), &saved, Vec::new()).unwrap();
        assert!(restored.codex.contains(codex_table::SKILLS, "fireball"));
        let owned = &restored.character.inventory.stacks;
        assert!(
            owned
                .iter()
                .all(|stack| restored.codex.contains(codex_table::ITEMS, &stack.item.0))
        );
    }
}

// --- 직업 제안 (SRV-173) ---

fn warrior_ready(state: &mut WorldState) {
    use living_world_domain::character::WeaponProficiency;
    use living_world_domain::ids::SkillId;
    use living_world_domain::item::WeaponType;
    state.character.weapon_proficiency.push(WeaponProficiency {
        weapon_type: WeaponType::Sword,
        counter: 30,
    });
    state.character.discover_skill(SkillId::new("power_strike"));
}

fn offer_notices(state: &WorldState) -> usize {
    state
        .events
        .since(EventSeq(0))
        .iter()
        .filter(|event| matches!(event.body, EventBody::ClassOfferAvailable { .. }))
        .count()
}

#[test]
fn class_offers_survive_a_restart_without_being_announced_again() {
    let mut state = base();
    warrior_ready(&mut state);
    reconcile_offers(&mut state);
    assert_eq!(state.offers.len(), 1);
    assert_eq!(offer_notices(&state), 1);
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, state.events.since(EventSeq(0))).unwrap();
    assert_eq!(restored.offers, state.offers);
    assert_eq!(offer_notices(&restored), 1);
}

#[test]
fn an_old_save_without_offers_is_evaluated_once_on_restore() {
    let mut state = base();
    warrior_ready(&mut state);
    let saved = capture(&state, NOW).unwrap();
    assert!(
        saved.characters[0].doc["offers"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.offers.len(), 1);
    assert_eq!(offer_notices(&restored), 1);
}

#[test]
fn completed_npc_events_survive_a_restart() {
    let mut state = base();
    assert!(state.character.complete_event("gate_patrol"));
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert!(restored.character.has_completed_event("gate_patrol"));
    // 옛 저장본(필드 없음)은 완료한 이벤트가 없다.
    let fresh = capture(&base(), NOW).unwrap();
    assert!(
        fresh.characters[0].doc["character"]
            .get("completed_events")
            .is_none()
    );
    assert!(
        !restore(base(), &fresh, Vec::new())
            .unwrap()
            .character
            .has_completed_event("gate_patrol")
    );
}

#[test]
fn evaluated_proposals_survive_a_restart_and_the_same_id_is_not_judged_twice() {
    use living_world_ai_client::{Accepted, ValidationContext, validate};
    use living_world_protocol::{
        AiLayer, DecisionSource, ProposalBody, ProposalDecided, ProposalEnvelope,
    };
    use living_world_rules::chief::ChiefAction;

    let mut state = base();
    assert!(state.proposals.seen.first_time("seen-1"));
    state.proposals.push(ProposalDecided {
        layer: AiLayer::Chief,
        proposer: "redfang_orcs".into(),
        accepted: false,
        reject_reason: Some("duplicate".into()),
        source: DecisionSource::Ai,
    });
    let saved = capture(&state, NOW).unwrap();
    let mut restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.proposals.recent().count(), 1);
    assert!(!restored.proposals.seen.first_time("seen-1"));
    // 옛 저장본(필드 없음)은 빈 장부다.
    let mut old = saved.clone();
    old.state.as_object_mut().unwrap().remove("proposals");
    assert_eq!(
        restore(base(), &old, Vec::new())
            .unwrap()
            .proposals
            .recent()
            .count(),
        0
    );
    // 같은 ID 는 재시작 뒤에도 `duplicate` 로 거부된다.
    let envelope = ProposalEnvelope {
        proposal_id: "seen-1".into(),
        layer: AiLayer::Chief,
        proposer: "redfang_orcs".into(),
        based_on_version: restored.state_version.0,
        body: ProposalBody::Chief {
            action: ChiefAction::Wait,
        },
    };
    let ctx = ValidationContext {
        state_version: restored.state_version.0,
        max_stale_versions: 10,
        now: GameTime(0),
        factions: &restored.politics.factions,
        territories: &restored.politics.territories,
        regions: &restored.map.regions,
        events: &restored.politics.events,
        risk: 0,
        trade_blocked: false,
    };
    let result: Result<Accepted, _> = validate(&envelope, &ctx, &mut restored.proposals.seen);
    assert_eq!(result.unwrap_err().code(), "duplicate");
}

#[test]
fn an_ai_staging_survives_a_restart_and_a_template_one_is_refilled() {
    use living_world_protocol::{EventStaging, LineSource};

    let mut state = base();
    let before = state.events.last_seq();
    state.append_event(
        "템플릿 문장".to_owned(),
        EventBody::ClassOfferWithdrawn {
            offer_id: "x".to_owned(),
        },
    );
    let seq = EventSeq(before.0 + 1);
    state
        .events
        .restage(
            seq,
            EventStaging {
                text: "AI 가 쓴 서술".to_owned(),
                source: LineSource::Ai,
            },
        )
        .unwrap();
    let saved = capture(&state, NOW).unwrap();
    // 저장소에는 본문·`text` 만 있다: 저장소에서 읽은 이벤트는 템플릿 서술이다.
    let mut stored = state.events.since(EventSeq(0));
    for event in &mut stored {
        event.staging = None;
    }
    let restored = restore(base(), &saved, stored.clone()).unwrap();
    let events = restored.events.since(EventSeq(0));
    let staged = events.iter().find(|event| event.seq == seq).unwrap();
    assert_eq!(staged.staging.as_ref().unwrap().source, LineSource::Ai);
    assert_eq!(staged.staging.as_ref().unwrap().text, "AI 가 쓴 서술");
    assert!(
        events
            .iter()
            .filter(|event| event.seq != seq)
            .all(|event| event.staging.as_ref().unwrap().source == LineSource::Template)
    );
    // 옛 저장본(필드 없음)은 모두 템플릿이다.
    let mut old = saved.clone();
    old.state.as_object_mut().unwrap().remove("stagings");
    let old = restore(base(), &old, stored).unwrap();
    assert!(
        old.events
            .since(EventSeq(0))
            .iter()
            .all(|event| event.staging.as_ref().unwrap().source == LineSource::Template)
    );
}

#[test]
fn the_quest_log_survives_a_restart_and_an_old_save_has_none() {
    let mut state = base();
    state
        .character
        .quests
        .accept("patrol_beasts", &NpcId::new("gate_captain"), 3);
    state
        .character
        .quests
        .cool_down(&NpcId::new("gate_innkeeper"), GameTime(99));
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.character.quests, state.character.quests);
    let fresh = capture(&base(), NOW).unwrap();
    assert!(fresh.characters[0].doc["character"].get("quests").is_none());
    assert!(
        restore(base(), &fresh, Vec::new())
            .unwrap()
            .character
            .quests
            .is_empty()
    );
}

#[test]
fn stat_points_and_allocations_give_the_same_values_after_a_restart() {
    use living_world_domain::stats::StatId;
    let mut state = base();
    state.character.unspent_points = 7;
    for _ in 0..4 {
        state.character.allocate_stat(StatId::Agi).unwrap();
    }
    state.character.trained.vitality = 1;
    state.character.stats = state.character.base_stats(state.character.level);
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    assert_eq!(restored.character, state.character);
    assert_eq!(restored.character.unspent_points, 3);
    assert_eq!(
        restored.character.stat_totals(restored.character.level),
        state.character.stat_totals(state.character.level)
    );
}

/// 옛 스탯 체계(저장본에 `stats_schema` 없음)로 만든다.
fn before_the_stat_system(state: &WorldState) -> living_world_storage::PersistedWorld {
    let mut saved = capture(state, NOW).unwrap();
    saved.state.as_object_mut().unwrap().remove("stats_schema");
    saved
}

#[test]
fn a_save_from_the_old_stat_system_is_refused_not_migrated() {
    use super::errors::{PersistError, STATS_SCHEMA};
    let saved = before_the_stat_system(&base());
    let error = restore(base(), &saved, Vec::new()).unwrap_err();
    assert!(
        matches!(error, PersistError::LegacyCharacter { found: 0, required } if required == STATS_SCHEMA),
        "{error}"
    );
    let message = error.to_string();
    assert!(
        message.contains("초기화") && message.contains("reset.sh"),
        "{message}"
    );
    // 지금 버전으로 저장한 것은 그대로 열린다.
    let current = capture(&base(), NOW).unwrap();
    assert!(restore(base(), &current, Vec::new()).is_ok());
}

#[tokio::test]
async fn starting_on_an_old_save_stops_and_leaves_the_stored_world_untouched() {
    use std::sync::Arc;

    use living_world_storage::{MemoryStorage, WorldStorage};

    use crate::boot::persisted;
    use crate::clock::ManualTime;
    use crate::world::DEV_WORLD_ID;

    let saved = before_the_stat_system(&base());
    let storage: Arc<dyn WorldStorage> = Arc::new(MemoryStorage::new());
    storage.commit(DEV_WORLD_ID, &[], &saved).await.unwrap();
    let time = Arc::new(ManualTime::new());
    let error = persisted(Arc::clone(&storage), time, 6.0, Some(7))
        .await
        .map(drop)
        .unwrap_err();
    assert!(error.to_string().contains("옛 스탯 체계"), "{error}");
    // 자동으로 지우지 않는다: 저장본은 그대로 있다.
    let kept = storage.load(DEV_WORLD_ID).await.unwrap().unwrap();
    assert_eq!(kept.state, saved.state);
}

#[test]
fn unit_sheets_and_unspent_points_give_the_same_values_after_a_restart() {
    use living_world_domain::stats::{BaseStats, StatId};
    use living_world_domain::unit::{Unit, UnitKind, UnitRarity, UnitStatSheet, UnitStatus};
    use living_world_rules::army::allocate_unit_stat;
    use living_world_rules::growth::grant_xp;

    let mut state = base();
    state.character.level = 30;
    let sheet = UnitStatSheet::new(
        UnitRarity::Legendary,
        BaseStats {
            strength: 5,
            vitality: 11,
            agility: 2,
            intellect: 0,
        },
        BaseStats {
            strength: 500,
            vitality: 900,
            agility: 200,
            intellect: 0,
        },
    );
    let mut unit = Unit {
        id: EntityId(91),
        name: "방패병".into(),
        kind: UnitKind::Mercenary,
        stats: sheet.derived(1).unwrap(),
        hp: 86,
        status: UnitStatus::Ready,
        growth: Default::default(),
        upkeep: Default::default(),
        sheet,
    };
    unit.growth.level = Some(1);
    unit.growth.xp = Some(0);
    grant_xp(&mut unit, None, &[], 100_000, 30);
    for stat in [StatId::Vit, StatId::Str, StatId::Agi, StatId::Int] {
        allocate_unit_stat(&mut unit, stat, &[]).unwrap();
    }
    let level = unit.growth.level_or_default();
    let unspent = unit.sheet.unspent_points(level);
    state.army.try_add(unit.clone()).unwrap();
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    let back = restored.army.get(EntityId(91)).unwrap();
    assert_eq!(back, &unit);
    assert_eq!(back.sheet.unspent_points(level), unspent);
    assert_eq!(back.sheet.derived(level), Some(back.stats));
}

#[test]
fn a_promoted_unit_gives_the_same_job_and_values_after_a_restart() {
    use living_world_domain::unit::{
        Unit, UnitKind, UnitRarity, UnitService, UnitStatSheet, UnitStatus,
    };
    use living_world_domain::world::static_world;
    use living_world_rules::army::promote_unit;

    let jobs = static_world().unwrap().unit_jobs;
    let sword = jobs.iter().find(|job| job.id == "sword_1").unwrap();
    let sheet = UnitStatSheet::new(UnitRarity::Epic, sword.base, sword.growth).with_job("sword_1");
    let mut unit = Unit {
        id: EntityId(92),
        name: "약탈병".into(),
        kind: UnitKind::Mercenary,
        stats: sheet.derived(150).unwrap(),
        hp: 50,
        status: UnitStatus::Ready,
        growth: Default::default(),
        upkeep: Default::default(),
        sheet,
    };
    unit.growth.level = Some(150);
    unit.growth.xp = Some(0);
    unit.sheet.service = UnitService {
        battles_won: 150,
        service_days: 20,
        last_lapse_day: Some(3),
        line_count: 1_500,
        boss_fights: 2,
    };
    let promoted = promote_unit(&unit, &jobs, 100, &[]).unwrap().unit;
    let mut state = base();
    state.army.try_add(promoted.clone()).unwrap();
    let saved = capture(&state, NOW).unwrap();
    let restored = restore(base(), &saved, Vec::new()).unwrap();
    let back = restored.army.get(EntityId(92)).unwrap();
    assert_eq!(back, &promoted);
    assert_eq!(back.sheet.job.as_deref(), Some("sword_2"));
    assert_eq!(back.sheet.service, unit.sheet.service);
    assert_eq!(back.sheet.derived(150), Some(back.stats));
}
