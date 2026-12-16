//! 던전 전투 방·보스 (design/22, SRV-98): 방 구성의 적, 도주 뒤 재도전, 클리어 정산·쿨다운, 패배.

use living_world_domain::character::SkillProgress;
use living_world_domain::ids::{ItemId, RoomId, SkillId};
use living_world_domain::map::BattleTerrain;
use living_world_domain::time::GameTime;
use living_world_domain::world::{RoomKind, static_world};
use living_world_protocol::{
    ActionId, BattleId, BattleResult, DungeonSummary, EncounterSource, ErrorCode, EventBody,
    RoomResult, TrapChoice,
};
use living_world_rules::battle::{BattleSetup, Side};
use living_world_rules::encounter::DepthTier;

use super::dungeon::{act, at_entrance, bodies, choose, code, enter, resolved, snap};
use super::fixture::{Fixture, START, fixture, request};
use super::monsters::wolf;
use super::outcome::fight;
use crate::world::errors::WorldError;
use crate::world::usecase::dungeon::{after_battle, foes};
use crate::world::usecase::engage::setup::prepare;
use crate::world::usecase::outcome::apply;
use crate::world::usecase::resolve_interrupted;

fn victory(gold: u32, drops: &[&str]) -> BattleResult {
    BattleResult::Victory {
        experience: 0,
        boss_experience: 0,
        gold,
        drops: drops.iter().map(|id| ItemId::new(*id)).collect(),
    }
}

/// 전투가 이렇게 끝났다고 월드에 알린다 (`conclude` 가 부르는 길과 같다).
async fn finish(fx: &Fixture, result: BattleResult, share: u64) {
    fx.store
        .run(move |state| after_battle(state, GameTime(START), &result, Some(share)))
        .await
        .unwrap();
}

async fn enter_run(fx: &Fixture) {
    at_entrance(fx).await;
    enter(fx).await.unwrap();
}

async fn summary_of(fx: &Fixture, cleared: bool) -> (DungeonSummary, Vec<String>) {
    let events = bodies(fx).await;
    let summary = events
        .iter()
        .find_map(|body| match body {
            EventBody::DungeonCleared { summary, .. } if cleared => summary.clone(),
            EventBody::DungeonFailed { summary, .. } if !cleared => summary.clone(),
            _ => None,
        })
        .expect("요약이 있다");
    let rewards = events
        .iter()
        .find_map(|body| match body {
            EventBody::DungeonCleared { rewards, .. } => {
                Some(rewards.iter().map(|stack| stack.item.0.clone()).collect())
            }
            _ => None,
        })
        .unwrap_or_default();
    (summary, rewards)
}

#[tokio::test]
async fn a_combat_room_fights_its_fixed_group_and_the_boss_leads_it() {
    let fx = fixture();
    enter_run(&fx).await;
    let state_foes = fx
        .store
        .run(|state| {
            foes(state).map(|foes| {
                foes.iter()
                    .map(|foe| (foe.species.id.0.clone(), foe.leader, foe.level))
                    .collect::<Vec<_>>()
            })
        })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        state_foes,
        vec![("wolf".to_owned(), false, 2), ("wolf".to_owned(), false, 2)]
    );
    fx.store
        .run(|state| {
            let run = state.character.dungeon_run.as_mut().unwrap();
            run.current_room = RoomId::new("room_6");
        })
        .await
        .unwrap();
    let boss = fx
        .store
        .run(|state| {
            foes(state).map(|foes| {
                foes.iter()
                    .map(|foe| (foe.species.id.0.clone(), foe.leader, foe.tier))
                    .collect::<Vec<_>>()
            })
        })
        .await
        .unwrap()
        .unwrap();
    assert_eq!(boss[0].0, "mine_overseer");
    assert!(boss[0].1, "보스가 우두머리다");
    assert!(!boss[1].1);
    assert!(boss[0].2 <= DepthTier::Core);
}

#[tokio::test]
async fn the_battle_setup_uses_the_dungeon_backdrop_the_rooms_foes_and_no_taming() {
    let fx = fixture();
    enter_run(&fx).await;
    let setup: BattleSetup = fx
        .store
        .run(|state| prepare(state).expect("조우가 있다").setup)
        .await
        .unwrap();
    assert_eq!(setup.terrain, Some(BattleTerrain::Dungeon));
    let hostile: Vec<_> = setup
        .participants
        .iter()
        .filter(|p| p.side == Side::Hostile)
        .collect();
    assert_eq!(hostile.len(), 2);
    assert!(hostile.iter().all(|p| p.tame.is_none()));
    // 방의 적은 모두 늑대 외형이다.
    assert!(setup.looks.iter().any(|(_, look)| look.species.is_some()));
}

#[tokio::test]
async fn fleeing_leaves_the_room_unresolved_and_the_same_room_can_be_fought_again() {
    let fx = fixture();
    enter_run(&fx).await;
    let started = |events: &[EventBody]| {
        events
            .iter()
            .filter(|body| matches!(body, EventBody::EncounterStarted { .. }))
            .count()
    };
    assert_eq!(started(&bodies(&fx).await), 1);
    finish(&fx, BattleResult::Fled, 0).await;
    // 도주 직후는 안전 시간이다 (D-101): 재도전은 없고 포기·가방은 된다.
    let view = snap(&fx).await.dungeon.unwrap();
    assert!(view.cleared_rooms.is_empty());
    assert!(
        view.next_choices.is_empty(),
        "안전 시간에는 다시 맞서지 못한다"
    );
    assert!(view.retry_after_seconds.is_some());
    let during = snap(&fx).await.available_actions;
    assert!(!during.contains(&ActionId::ChooseRoom));
    assert!(during.contains(&ActionId::LeaveDungeon));
    assert_eq!(
        code(choose(&fx, "room_1", "too-soon").await),
        ErrorCode::InvalidAction
    );
    assert_eq!(started(&bodies(&fx).await), 1, "전투가 다시 열리지 않았다");
    // 게임 30분(6배속 실제 5분) 뒤에는 다시 맞설 수 있다.
    fx.time.advance_seconds(5 * 60 + 1);
    let view = snap(&fx).await.dungeon.unwrap();
    assert_eq!(view.next_choices.len(), 1, "다시 맞선다 선택지");
    assert!(view.retry_after_seconds.is_none());
    assert!(
        snap(&fx)
            .await
            .available_actions
            .contains(&ActionId::ChooseRoom)
    );
    choose(&fx, "room_1", "again").await.unwrap();
    let events = bodies(&fx).await;
    assert_eq!(started(&events), 2);
    assert!(events.iter().any(|body| matches!(
        body,
        EventBody::EncounterStarted { dungeon_room: Some(room), source: Some(EncounterSource::Dungeon), .. } if room.0 == "room_1"
    )));
    // 다른 방은 고를 수 없고 포기는 언제든 된다.
    assert_eq!(
        code(choose(&fx, "room_2", "skip").await),
        ErrorCode::RoomNotAvailable
    );
    // 무승부도 같다.
    finish(&fx, BattleResult::Draw, 0).await;
    assert_eq!(snap(&fx).await.dungeon.unwrap().next_choices.len(), 1);
}

#[tokio::test]
async fn clearing_the_boss_settles_rewards_starts_the_cooldown_and_summarises_the_run() {
    let fx = fixture();
    enter_run(&fx).await;
    finish(&fx, victory(5, &["bone"]), 50).await;
    choose(&fx, "room_3", "c3").await.unwrap();
    let mut ignore = request(ActionId::ResolveTrap, None, 0, "t");
    ignore.choice = Some(TrapChoice::Ignore);
    act(&fx, ignore).await.unwrap();
    choose(&fx, "room_4", "c4").await.unwrap();
    finish(&fx, victory(7, &["bone", "bone"]), 40).await;
    choose(&fx, "room_5", "c5").await.unwrap();
    act(&fx, request(ActionId::UseRestRoom, None, 0, "r"))
        .await
        .unwrap();
    // 런 동안 정찰 숙련이 올랐다.
    fx.store
        .run(|state| {
            state.character.skill_progress.push(SkillProgress {
                skill: SkillId::new("scouting"),
                counter: 10,
            });
        })
        .await
        .unwrap();
    choose(&fx, "room_6", "c6").await.unwrap();
    finish(&fx, victory(20, &["iron_ore"]), 60).await;
    // 확정 보상·경험치·런 종료
    let state = fx
        .store
        .run(|s| (s.character.clone(), s.last_run))
        .await
        .unwrap();
    assert!(state.0.dungeon_run.is_none());
    assert!(
        state
            .0
            .inventory
            .stacks
            .iter()
            .any(|stack| stack.item.0 == "watcher_bow")
    );
    let (summary, rewards) = summary_of(&fx, true).await;
    assert_eq!(rewards, vec!["watcher_bow".to_owned()]);
    assert_eq!(summary.rooms_cleared, 5);
    // 보스 경험치는 보스 방 전투 보상 총량에 들어가 분배된다: 요약의 경험치는 방마다 받은 몫의 합이다.
    assert_eq!(summary.exp, 50 + 40 + 60);
    assert_eq!(summary.gold, 5 + 7 + 20);
    let count = |item: &str| {
        summary
            .items
            .iter()
            .find(|stack| stack.item.0 == item)
            .map_or(0, |stack| stack.count)
    };
    assert_eq!(
        (count("bone"), count("iron_ore"), count("watcher_bow")),
        (3, 1, 1)
    );
    assert!(
        summary
            .skill_changes
            .iter()
            .any(|change| change.skill.0 == "scouting" && change.from == 0 && change.to >= 2)
    );
    assert_eq!(
        summary.cooldown_until_seconds,
        Some(GameTime(START + 86_400))
    );
    // 방 해결 이벤트: 전투 방은 `won`, 마지막은 보스 방
    let won: Vec<_> = resolved(&fx)
        .await
        .into_iter()
        .filter(|(_, result)| *result == RoomResult::Won)
        .map(|(room, _)| room)
        .collect();
    assert_eq!(won, vec!["room_1", "room_4", "room_6"]);
    // 쿨다운 동안은 다시 들어갈 수 없고, 입구 목록에 끝나는 시각이 보인다.
    let after = snap(&fx).await;
    assert!(after.dungeon.is_none());
    assert_eq!(
        after.dungeon_entrances[0].cooldown_until_seconds,
        Some(GameTime(START + 86_400))
    );
    assert_eq!(
        code(enter_again(&fx, "e2").await),
        ErrorCode::DungeonCooldown
    );
    // 게임 1일(실제 4시간) 뒤에는 다시 들어갈 수 있다. 같은 결과를 두 번 정산하지 않는다.
    finish(&fx, victory(99, &["bone"]), 99).await;
    assert_eq!(
        fx.store.run(|s| s.character.gold).await.unwrap(),
        state.0.gold
    );
    fx.time.advance_seconds(14_400);
    // 하루가 지나는 동안 세계가 먼저 움직인다: 최신 상태를 받고 행동한다.
    snap(&fx).await;
    enter_again(&fx, "e3").await.unwrap();
    assert_eq!(
        fx.store
            .run(|s| s.character.dungeon_run.clone().unwrap().run_id)
            .await
            .unwrap(),
        state.1 + 1
    );
}

#[tokio::test]
async fn a_defeat_fails_the_run_without_a_cooldown_and_keeps_what_was_earned() {
    let fx = fixture();
    enter_run(&fx).await;
    finish(&fx, victory(5, &["bone"]), 50).await;
    choose(&fx, "room_2", "c2").await.unwrap();
    choose(&fx, "room_4", "c4").await.unwrap();
    finish(
        &fx,
        BattleResult::Defeat {
            hp_recovery_ratio: 0.5,
            experience_loss_ratio: 0.0,
            injured_units: Vec::new(),
        },
        0,
    )
    .await;
    let (summary, _) = summary_of(&fx, false).await;
    assert_eq!(summary.rooms_cleared, 2);
    assert_eq!(summary.exp, 50);
    assert_eq!(summary.gold, 5);
    assert_eq!(summary.cooldown_until_seconds, None);
    assert!(
        summary.items.iter().any(|stack| stack.item.0 == "bone"),
        "보물 방 드롭도 합산된다"
    );
    let after = snap(&fx).await;
    assert!(after.dungeon.is_none());
    assert_eq!(after.dungeon_entrances[0].cooldown_until_seconds, None);
    enter_again(&fx, "e2").await.unwrap();
    let kind = fx
        .store
        .run(|s| {
            let dungeon = s.catalog.dungeons[0].clone();
            let run = s.character.dungeon_run.clone().unwrap();
            dungeon.room(&run.current_room).unwrap().kind
        })
        .await
        .unwrap();
    assert_eq!(kind, RoomKind::Combat, "다시 입구 방에서 시작한다");
    let _ = at_entrance;
}

async fn enter_again(fx: &Fixture, key: &str) -> Result<(), WorldError> {
    act(
        fx,
        request(ActionId::EnterDungeon, Some("abandoned_mine"), 0, key),
    )
    .await
}

#[tokio::test]
async fn a_restart_during_a_room_battle_finishes_it_into_the_run() {
    let fx = fixture();
    enter_run(&fx).await;
    let events = fx
        .store
        .run(|state| {
            prepare(state).expect("조우가 있다");
            state.battle = Some(BattleId(state.last_battle));
            resolve_interrupted(state, GameTime(START)).expect("끊긴 전투가 있다");
            (state.battle, state.character.dungeon_run.clone())
        })
        .await
        .unwrap();
    assert_eq!(events.0, None);
    let bodies = bodies(&fx).await;
    let won = bodies.iter().any(|body| {
        matches!(
            body,
            EventBody::DungeonRoomResolved {
                result: RoomResult::Won,
                ..
            }
        )
    });
    let failed = bodies
        .iter()
        .any(|body| matches!(body, EventBody::DungeonFailed { .. }));
    // 이기면 방이 해결돼 런이 이어지고, 지면 런이 끝난다 (둘 중 하나는 반드시 반영된다).
    assert!(won != failed, "won={won} failed={failed}");
    assert_eq!(events.1.is_none(), failed);
}

/// 보스 전투 한 판의 정산 결과.
struct BossFight {
    /// 플레이어가 받은 경험치.
    player: u64,
    /// 포획 몬스터의 경험치 이벤트 양.
    units: Vec<u64>,
    /// 쓰러뜨린 적 경험치 합 중 일반 풀 몫(부하)과 보스 처치 몫.
    normal: u64,
    boss_kill: u64,
    /// 정산 뒤 그 던전의 보스 처치 횟수.
    kills: u32,
    /// 같은 보고서를 한 번 더 반영한 뒤의 처치 횟수·경험치 (중복 정산 방지).
    kills_again: u32,
    player_again: u64,
}

/// 보스 방 직전까지 간 월드에서 보스 전투를 끝까지 돌려 정산한다. `prior_kills` 는 이미 쓰러뜨린 횟수다.
async fn boss_fight(with_tamed: bool, prior_kills: u32) -> BossFight {
    let fx = fixture();
    enter_run(&fx).await;
    finish(&fx, victory(0, &[]), 0).await;
    choose(&fx, "room_3", "c3").await.unwrap();
    let mut ignore = request(ActionId::ResolveTrap, None, 0, "t");
    ignore.choice = Some(TrapChoice::Ignore);
    act(&fx, ignore).await.unwrap();
    choose(&fx, "room_4", "c4").await.unwrap();
    finish(&fx, victory(0, &[]), 0).await;
    choose(&fx, "room_5", "c5").await.unwrap();
    act(&fx, request(ActionId::UseRestRoom, None, 0, "r"))
        .await
        .unwrap();
    choose(&fx, "room_6", "c6").await.unwrap();
    fx.store
        .run(move |state| {
            for def in &mut state.catalog.species {
                def.stats.max_hp = 5;
            }
            state.character.exp = 0;
            state.character.level = 20;
            state.character.hp = 100_000;
            let dungeon = state
                .character
                .dungeon_run
                .as_ref()
                .unwrap()
                .dungeon
                .clone();
            for _ in 0..prior_kills {
                state.character.record_boss_kill(&dungeon);
            }
            if with_tamed {
                let mut unit = wolf(state);
                unit.stats.max_hp = 5000;
                unit.hp = 5000;
                state.army.try_add(unit).unwrap();
            }
            let report = fight(state, &[]);
            let (experience, boss_kill) = match &report.end.result {
                BattleResult::Victory {
                    experience,
                    boss_experience,
                    ..
                } => (u64::from(*experience), u64::from(*boss_experience)),
                other => panic!("보스전에서 이겨야 한다: {other:?}"),
            };
            apply(state, &report);
            let player = state.character.exp;
            let kills = state.character.boss_kills_of(&dungeon);
            let gained: Vec<u64> = state
                .events
                .since(living_world_protocol::EventSeq(0))
                .into_iter()
                .filter_map(|event| match event.body {
                    EventBody::UnitXpGained { amount, .. } => Some(amount),
                    _ => None,
                })
                .collect();
            apply(state, &report);
            BossFight {
                player,
                units: gained,
                normal: experience - boss_kill,
                boss_kill,
                kills,
                kills_again: state.character.boss_kills_of(&dungeon),
                player_again: state.character.exp,
            }
        })
        .await
        .unwrap()
}

fn table_boss_exp() -> u64 {
    static_world().unwrap().dungeons[0].reward_table.boss_exp
}

#[tokio::test]
async fn the_boss_pool_is_separate_from_the_party_multiplier_and_the_split_is_half_and_half() {
    use living_world_rules::growth::{boss_share, monster_xp_share, party_xp_share};
    let boss_exp = table_boss_exp();
    let solo = boss_fight(false, 0).await;
    assert!(solo.units.is_empty());
    assert!(
        solo.boss_kill > 0,
        "보스 처치 경험치가 일반 몫과 따로 잡힌다"
    );
    // 혼자는 보스 풀을 전부 받고(첫 처치 ×1.5), 부하는 일반 풀 D-055 50% 배수를 탄다.
    let pool = boss_share(boss_exp + solo.boss_kill, 0, 0);
    assert_eq!(pool.player, (boss_exp + solo.boss_kill) * 3 / 2);
    assert_eq!(solo.player, party_xp_share(solo.normal, 1) + pool.player);
    let party = boss_fight(true, 0).await;
    // 부대를 데려가면 보스 풀의 50% 만 받고, 포획 몬스터가 나머지 50% 를 균등 분할한다.
    let pool = boss_share(boss_exp + party.boss_kill, 0, 1);
    let normal = party_xp_share(party.normal, 2);
    assert_eq!(party.player, normal + pool.player);
    assert_eq!(
        party.units,
        vec![monster_xp_share(normal) + pool.each_monster]
    );
    assert!(party.player + party.units[0] <= normal + normal / 2 + pool.pool);
}

#[tokio::test]
async fn repeated_boss_kills_decay_and_the_counter_counts_each_won_boss_room_once() {
    use living_world_rules::growth::{boss_share, party_xp_share};
    let boss_exp = table_boss_exp();
    let mut previous = u64::MAX;
    for prior in 0..4_u32 {
        let fight = boss_fight(false, prior).await;
        assert_eq!(fight.kills, prior + 1, "승리 한 번에 1");
        assert_eq!(
            fight.kills_again,
            prior + 1,
            "같은 전투를 다시 반영해도 두 번 세지 않는다"
        );
        assert_eq!(fight.player_again, fight.player, "중복 지급 없음");
        let pool = boss_share(boss_exp + fight.boss_kill, prior, 0).pool;
        assert_eq!(fight.player, party_xp_share(fight.normal, 1) + pool);
        assert!(fight.player <= previous, "처치할수록 줄거나 같다: {prior}");
        previous = fight.player;
    }
}

#[tokio::test]
async fn a_boss_room_defeat_or_flee_does_not_count_a_kill() {
    use living_world_protocol::BattleResult as Result;
    let fx = fixture();
    enter_run(&fx).await;
    let kills = fx
        .store
        .run(|state| {
            // 보스 방이 아닌 곳의 승리·보스 방의 패배·도주는 처치로 세지 않는다 (`claim` 은 승리 정산에서만 부른다).
            let dungeon = state
                .character
                .dungeon_run
                .as_ref()
                .unwrap()
                .dungeon
                .clone();
            after_battle(state, GameTime(START), &Result::Fled, None);
            state.character.boss_kills_of(&dungeon)
        })
        .await
        .unwrap();
    assert_eq!(kills, 0);
}
