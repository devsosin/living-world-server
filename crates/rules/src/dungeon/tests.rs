use living_world_domain::character::{Character, RunStatus};
use living_world_domain::ids::{DungeonId, RoomId};
use living_world_domain::time::GameTime;
use living_world_domain::world::{Dungeon, RoomKind, static_world};

use super::*;

const NOW: GameTime = GameTime(1_000);

fn mine() -> (Dungeon, Character) {
    let world = static_world().unwrap();
    let dungeon = world
        .dungeons
        .into_iter()
        .find(|d| d.id == DungeonId::new("abandoned_mine"))
        .unwrap();
    (dungeon, world.character)
}

fn room(id: &str) -> RoomId {
    RoomId::new(id)
}

fn rest(hero: &mut Character, dungeon: &Dungeon) -> Result<(u32, u32), DungeonError> {
    let (max_hp, max_mp) = (hero.stats.max_hp, hero.stats.max_mp);
    use_rest(hero, dungeon, max_hp, max_mp)
}

#[test]
fn entering_needs_the_entrance_and_no_active_run_and_no_cooldown() {
    let (dungeon, mut hero) = mine();
    assert_eq!(
        enter(&mut hero, &dungeon, 1, false, NOW),
        Err(DungeonError::NotAtEntrance)
    );
    enter(&mut hero, &dungeon, 1, true, NOW).unwrap();
    assert_eq!(
        hero.dungeon_run.as_ref().unwrap().current_room,
        room("room_1")
    );
    assert_eq!(
        enter(&mut hero, &dungeon, 2, true, NOW),
        Err(DungeonError::AlreadyInDungeon)
    );
}

#[test]
fn rooms_go_forward_only_and_need_the_current_room_resolved() {
    let (dungeon, mut hero) = mine();
    enter(&mut hero, &dungeon, 1, true, NOW).unwrap();
    assert_eq!(
        choose_room(&mut hero, &dungeon, &room("room_2")),
        Err(DungeonError::RoomNotResolved)
    );
    assert!(previews(&dungeon, hero.dungeon_run.as_ref().unwrap(), None).is_empty());
    resolve_room(&mut hero, &dungeon).unwrap();
    let choices = previews(&dungeon, hero.dungeon_run.as_ref().unwrap(), None);
    assert_eq!(choices.len(), 2);
    assert!(choices.iter().all(|c| c.kind.is_none()));
    // 이어지지 않은 방·이미 지나온 방은 고를 수 없다.
    assert_eq!(
        choose_room(&mut hero, &dungeon, &room("room_4")),
        Err(DungeonError::RoomNotAvailable)
    );
}

#[test]
fn scouting_five_reveals_the_next_room_kinds() {
    let (dungeon, mut hero) = mine();
    enter(&mut hero, &dungeon, 1, true, NOW).unwrap();
    resolve_room(&mut hero, &dungeon).unwrap();
    let run = hero.dungeon_run.as_ref().unwrap();
    let kinds: Vec<_> = previews(&dungeon, run, Some(5))
        .into_iter()
        .map(|p| p.kind)
        .collect();
    assert_eq!(kinds, [Some(RoomKind::Treasure), Some(RoomKind::Trap)]);
    assert!(
        previews(&dungeon, run, Some(4))
            .iter()
            .all(|p| p.kind.is_none())
    );
}

#[test]
fn a_full_run_clears_at_the_boss_and_starts_the_cooldown() {
    let (dungeon, mut hero) = mine();
    enter(&mut hero, &dungeon, 7, true, NOW).unwrap();
    // 입구 방 → 보물 → 전투 → 휴식(`use_rest` 가 해결) → 보스.
    for next in ["room_2", "room_4", "room_5", "room_6"] {
        let resolved = hero.dungeon_run.as_ref().unwrap().room_resolved;
        if !resolved {
            resolve_room(&mut hero, &dungeon).unwrap();
        }
        choose_room(&mut hero, &dungeon, &room(next)).unwrap();
        if next == "room_5" {
            rest(&mut hero, &dungeon).unwrap();
        }
    }
    let outcome = resolve_room(&mut hero, &dungeon).unwrap();
    assert!(outcome.cleared);
    let run = end_run(&mut hero, &dungeon, RunStatus::Cleared, NOW).unwrap();
    assert_eq!(run.status, RunStatus::Cleared);
    assert!(hero.dungeon_run.is_none());
    let until = GameTime(NOW.0 + 86_400);
    assert_eq!(
        enter(&mut hero, &dungeon, 8, true, GameTime(NOW.0 + 86_399)),
        Err(DungeonError::Cooldown { until })
    );
    enter(&mut hero, &dungeon, 8, true, until).unwrap();
}

#[test]
fn leaving_abandons_without_a_cooldown_and_resets_progress() {
    let (dungeon, mut hero) = mine();
    enter(&mut hero, &dungeon, 1, true, NOW).unwrap();
    resolve_room(&mut hero, &dungeon).unwrap();
    let run = leave(&mut hero, &dungeon, NOW).unwrap();
    assert_eq!(run.status, RunStatus::Abandoned);
    assert!(hero.dungeon_cooldowns.is_empty());
    enter(&mut hero, &dungeon, 2, true, NOW).unwrap();
    assert!(hero.dungeon_run.as_ref().unwrap().cleared_rooms.is_empty());
    assert_eq!(
        leave(
            &mut Character {
                dungeon_run: None,
                ..hero.clone()
            },
            &dungeon,
            NOW
        ),
        Err(DungeonError::NotInDungeon)
    );
}

#[test]
fn the_rest_room_heals_half_once_per_run() {
    let (dungeon, mut hero) = mine();
    hero.hp = 10;
    hero.mp = 0;
    enter(&mut hero, &dungeon, 1, true, NOW).unwrap();
    assert_eq!(
        rest(&mut hero, &dungeon),
        Err(DungeonError::RestUnavailable)
    );
    for next in ["room_2", "room_4", "room_5"] {
        resolve_room(&mut hero, &dungeon).unwrap();
        choose_room(&mut hero, &dungeon, &room(next)).unwrap();
    }
    let (hp, mp) = rest(&mut hero, &dungeon).unwrap();
    assert_eq!(hp, hero.stats.max_hp / 2);
    assert_eq!(mp, hero.stats.max_mp / 2);
    assert_eq!(hero.hp, 10 + hp);
    assert_eq!(
        rest(&mut hero, &dungeon),
        Err(DungeonError::RestUnavailable)
    );
}

#[test]
fn the_trap_chance_follows_the_formula_and_is_clamped() {
    assert!((trap_success_chance(None, 0) - 0.5).abs() < 1e-9);
    assert!((trap_success_chance(Some(3), 0) - 0.74).abs() < 1e-9);
    assert!((trap_success_chance(Some(5), 10) - 0.95).abs() < 1e-9);
    assert!((trap_success_chance(Some(5), 100) - TRAP_CHANCE_MAX).abs() < 1e-9);
}

#[test]
fn a_failed_disarm_costs_fifteen_percent_but_never_kills() {
    let chance = 0.5;
    assert_eq!(
        resolve_trap(TrapChoice::Attempt, chance, 0.49, 100, 100),
        TrapOutcome::Disarmed
    );
    assert_eq!(
        resolve_trap(TrapChoice::Attempt, chance, 0.5, 100, 100),
        TrapOutcome::Failed { damage: 15 }
    );
    assert_eq!(
        resolve_trap(TrapChoice::Attempt, chance, 0.9, 10, 100),
        TrapOutcome::Failed { damage: 9 }
    );
    assert_eq!(
        resolve_trap(TrapChoice::Attempt, chance, 0.9, 1, 100),
        TrapOutcome::Failed { damage: 0 }
    );
    assert_eq!(
        resolve_trap(TrapChoice::Ignore, chance, 0.9, 50, 100),
        TrapOutcome::Ignored
    );
}

#[test]
fn the_same_seed_and_run_give_the_same_rolls_and_loot() {
    let (dungeon, _) = mine();
    let r = room("room_3");
    assert_eq!(room_roll(9, 4, &r, 1), room_roll(9, 4, &r, 1));
    assert_ne!(room_roll(9, 4, &r, 1), room_roll(9, 5, &r, 1));
    assert_ne!(room_roll(9, 4, &r, 1), room_roll(9, 4, &room("room_2"), 1));
    assert!((0.0..1.0).contains(&room_roll(1, 1, &r, 1)));
    let loot = &dungeon.reward_table.loot;
    let a = roll_loot(loot, 9, 4, &room("room_2"));
    assert_eq!(a, roll_loot(loot, 9, 4, &room("room_2")));
    // 여러 런에 걸쳐 무언가는 나오고 수량은 범위 안이다.
    let drops: Vec<_> = (0..50)
        .flat_map(|run| roll_loot(loot, 9, run, &room("room_2")))
        .collect();
    assert!(!drops.is_empty());
    assert!(drops.iter().all(|(_, count)| (1..=6).contains(count)));
}
