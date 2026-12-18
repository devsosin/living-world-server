//! 스킬 발견·숙련·무기 숙련, 스탯 요건, 시작 무기·직업 선택·전직 (design/21).

use std::future::Future;

use living_world_domain::EntityId;
use living_world_domain::character::{Job, WeaponProficiency};
use living_world_domain::ids::{ItemId, MonsterSpeciesId, SkillId};
use living_world_domain::item::WeaponType;
use living_world_domain::stats::{StatId, derive};
use living_world_protocol::{
    ActionId, CharacterJob, Encounter, ErrorCode, EventBody, EventSeq, WeaponType as WireWeapon,
};
use living_world_rules::battle::{
    Ability, BattleCommand, CommandError, Tick, start_battle, validate_command,
};
use tokio::runtime::Handle;
use tokio::task::block_in_place;

use super::fixture::{fixture, request};
use super::outcome::{fight, sturdy, tame_log, world};
use crate::world::errors::WorldError;
use crate::world::repository::ClientSignal;
use crate::world::types::WorldState;
use crate::world::usecase::engage::setup::prepare;
use crate::world::usecase::outcome::apply;
use crate::world::usecase::skills::catalog_view;
use crate::world::usecase::snapshot;

fn skill(id: &str) -> SkillId {
    SkillId::new(id)
}

/// 처음엔 발견한 스킬이 없고 검을 쥔, 상대가 적당히 단단한 월드.
fn fresh(species: &str) -> WorldState {
    let mut state = world(species);
    state.character.skills.clear();
    state.character.skill_progress.clear();
    state.character.taming = 0;
    state.character.equipment.weapon = Some(ItemId::new("worn_sword"));
    for def in &mut state.catalog.species {
        def.stats.max_hp = 120;
    }
    state
}

fn events(state: &WorldState) -> Vec<EventBody> {
    state
        .events
        .since(EventSeq(0))
        .into_iter()
        .map(|event| event.body)
        .collect()
}

fn discovered(state: &WorldState) -> Vec<String> {
    events(state)
        .into_iter()
        .filter_map(|body| match body {
            EventBody::SkillDiscovered { skill } => Some(skill.0),
            _ => None,
        })
        .collect()
}

fn play(state: &mut WorldState, log: &[(Tick, BattleCommand)]) {
    let report = fight(state, log);
    apply(state, &report);
}

#[test]
fn landing_five_sword_hits_in_one_battle_discovers_power_strike_exactly_once() {
    let mut state = fresh("orc_scout");
    play(&mut state, &[]);
    assert!(discovered(&state).contains(&"power_strike".to_owned()));
    assert!(state.character.has_skill(&skill("power_strike")));
    assert_eq!(state.character.mastery_of(&skill("power_strike")), Some(1));
    let before = discovered(&state).len();
    // 같은 조건을 다시 채워도 한 번 발견한 스킬은 다시 발견되지 않는다.
    let mut again = state;
    again.encounter = Some(Encounter {
        id: EntityId(1_000_002),
        species: MonsterSpeciesId::new("orc_scout"),
        name: "orc_scout".into(),
        tameable: false,
        count: 1,
        depth: 0,
        level: 1,
    });
    play(&mut again, &[]);
    assert_eq!(
        discovered(&again)
            .iter()
            .filter(|id| *id == "power_strike")
            .count(),
        1
    );
    assert!(discovered(&again).len() >= before);
}

#[test]
fn the_sword_proficiency_grows_with_hits_and_announces_a_new_level() {
    let mut state = fresh("orc_scout");
    state.character.weapon_proficiency.push(WeaponProficiency {
        weapon_type: WeaponType::Sword,
        counter: 9,
    });
    play(&mut state, &[]);
    assert!(events(&state).iter().any(|body| matches!(
        body,
        EventBody::WeaponProficiencyUp {
            weapon_type: WireWeapon::Sword,
            level
        } if *level >= 2
    )));
    let entry = &state.character.weapon_proficiency[0];
    assert!(entry.counter > 9 && entry.level() >= 2);
}

#[test]
fn using_a_skill_trains_it_and_a_new_mastery_level_is_announced() {
    let mut state = fresh("orc_scout");
    state.character.discover_skill(skill("guard"));
    state.character.skill_progress[0].counter = 9;
    let cast = (
        1,
        BattleCommand::UseSkill {
            skill: Ability::Guard,
            target: None,
        },
    );
    play(&mut state, &[cast]);
    assert!(events(&state).iter().any(|body| matches!(
        body,
        EventBody::SkillMasteryUp { skill, level: 2 } if skill.0 == "guard"
    )));
}

#[test]
fn the_first_capture_attempt_discovers_taming_and_the_mastery_feeds_the_formula() {
    let mut state = fresh("wolf");
    sturdy(&mut state);
    play(&mut state, &tame_log(1_000_001));
    assert!(discovered(&state).contains(&"taming".to_owned()));
    // 숙련이 포획 식의 조련 항으로 들어간다.
    let mut skilled = fresh("wolf");
    skilled.character.discover_skill(skill("taming"));
    skilled.character.skill_progress[0].counter = 30; // 숙련 3
    let setup = prepare(&mut skilled).unwrap().setup;
    let player = setup.participants.iter().find(|p| p.is_player_character);
    assert_eq!(player.unwrap().taming_skill, 3);
    let mut unskilled = fresh("wolf");
    let setup = prepare(&mut unskilled).unwrap().setup;
    assert_eq!(
        setup
            .participants
            .iter()
            .find(|p| p.is_player_character)
            .unwrap()
            .taming_skill,
        0
    );
}

#[test]
fn a_discovered_skill_below_its_stat_requirement_is_rejected_with_the_needed_value() {
    let mut state = fresh("wolf");
    state.character.discover_skill(skill("guard"));
    for def in &mut state.catalog.skills {
        if def.id.0 == "guard" {
            def.requirements[0].min = 99;
        }
    }
    let setup = prepare(&mut state).unwrap().setup;
    let battle = start_battle(setup).unwrap();
    let guard = BattleCommand::UseSkill {
        skill: Ability::Guard,
        target: None,
    };
    let error = validate_command(&battle, EntityId(1), &guard).unwrap_err();
    assert!(matches!(
        error,
        CommandError::RequirementNotMet { required: 99, .. }
    ));
    assert_eq!(ErrorCode::from(error), ErrorCode::SkillRequirementNotMet);
    // 장비로 채우면 쓸 수 있다: 방어 요건을 낮추고 다시 본다.
    state.catalog.skills.iter_mut().for_each(|def| {
        if def.id.0 == "guard" {
            def.requirements[0].min = 1;
        }
    });
    let battle = start_battle(prepare(&mut state).unwrap().setup).unwrap();
    assert!(validate_command(&battle, EntityId(1), &guard).is_ok());
}

#[test]
fn an_undiscovered_skill_cannot_be_used_in_battle() {
    let mut state = fresh("wolf");
    let battle = start_battle(prepare(&mut state).unwrap().setup).unwrap();
    for id in [Ability::Guard, Ability::PowerStrike, Ability::Fireball] {
        let command = BattleCommand::UseSkill {
            skill: id,
            target: Some(EntityId(1_000_001)),
        };
        assert_eq!(
            validate_command(&battle, EntityId(1), &command),
            Err(CommandError::InvalidSkill)
        );
    }
}

#[tokio::test]
async fn snapshot_and_events_never_reveal_undiscovered_skills() {
    let fx = fixture();
    fx.store
        .run(|state| {
            state.character.skills.clear();
            state.codex = Default::default();
            state.character.skill_progress.clear();
            state.character.discover_skill(SkillId::new("fireball"));
        })
        .await
        .unwrap();
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    let ids: Vec<_> = snap
        .catalog
        .as_ref()
        .unwrap()
        .skills
        .iter()
        .map(|s| s.id.0.clone())
        .collect();
    assert_eq!(ids, vec!["fireball"]);
    let fill = &snap.character.skill_progress;
    assert_eq!((fill.len(), fill[0].mastery), (1, 1));
    assert_eq!(snap.character.skills, vec![skill("fireball")]);
    // 통솔 단계 필드 `army.leadership_tier` 는 스킬 ID 가 아니다 (D-162).
    let json = serde_json::to_string(&snap)
        .unwrap()
        .replace("leadership_tier", "");
    for hidden in [
        "guard",
        "power_strike",
        "aimed_shot",
        "iron_skin",
        "scouting",
        "tracking",
        "field_medicine",
        "leadership",
        "trade_sense",
        "haggling",
    ] {
        assert!(!json.contains(hidden), "{hidden} 이 스냅샷에 새었다");
    }
    // 진행 표시는 모호하다: 카운터·임계는 나가지 않는다.
    assert!(!json.contains("\"counter\"") && !json.contains("threshold"));
}

fn act_result(
    fx: &super::fixture::Fixture,
    id: ActionId,
    target: &str,
    key: &str,
) -> Result<(), WorldError> {
    futures_lite_block(async {
        let version = fx.version().await;
        fx.act(request(id, Some(target), version.0, key)).await
    })
}

fn futures_lite_block<F: Future>(future: F) -> F::Output {
    block_in_place(|| Handle::current().block_on(future))
}

fn code(result: Result<(), WorldError>) -> ErrorCode {
    match result {
        Err(WorldError::Rejected(error)) => error.code,
        other => panic!("거절이어야 한다: {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_starting_weapon_is_chosen_once_equips_and_keeps_the_job() {
    let fx = fixture();
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(
        snap.available_actions
            .contains(&ActionId::ChooseStartingWeapon)
    );
    assert_eq!(snap.character.starting_weapon_options.len(), 4);
    assert!(!snap.character.starting_weapon_chosen);
    act_result(&fx, ActionId::ChooseStartingWeapon, "hunting_bow", "w1").unwrap();
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(snap.character.starting_weapon_chosen);
    assert!(snap.character.starting_weapon_options.is_empty());
    assert_eq!(snap.character.job, CharacterJob::Adventurer);
    assert_eq!(
        snap.character.equipment.unwrap().weapon,
        Some(ItemId::new("hunting_bow"))
    );
    assert_eq!(
        snap.character.weapon_proficiency[0].weapon_type,
        WireWeapon::Bow
    );
    assert!(
        !snap
            .available_actions
            .contains(&ActionId::ChooseStartingWeapon)
    );
    assert_eq!(
        code(act_result(
            &fx,
            ActionId::ChooseStartingWeapon,
            "dagger",
            "w2"
        )),
        ErrorCode::StartingWeaponAlreadyChosen
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_non_starting_weapon_is_item_not_found() {
    let fx = fixture();
    assert_eq!(
        code(act_result(
            &fx,
            ActionId::ChooseStartingWeapon,
            "iron_sword",
            "w"
        )),
        ErrorCode::ItemNotFound
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_class_is_only_selectable_after_proficiency_and_skill_and_only_once() {
    let fx = fixture();
    // 요건 미충족: 후보도 없고 요청도 거절된다. 요건 내용은 알리지 않는다.
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(snap.character.class_options.is_empty());
    assert!(!snap.available_actions.contains(&ActionId::ChooseClass));
    assert_eq!(
        code(act_result(&fx, ActionId::ChooseClass, "warrior", "c0")),
        ErrorCode::ClassRequirementNotMet
    );
    fx.store
        .run(|state| {
            state.character.weapon_proficiency.push(WeaponProficiency {
                weapon_type: WeaponType::Sword,
                counter: 30,
            });
            state.character.discover_skill(SkillId::new("power_strike"));
        })
        .await
        .unwrap();
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert!(snap.available_actions.contains(&ActionId::ChooseClass));
    assert_eq!(snap.character.class_options.len(), 1);
    assert_eq!(snap.character.class_options[0].job, CharacterJob::Warrior);
    // 후보가 아닌 직업은 거절된다.
    assert_eq!(
        code(act_result(&fx, ActionId::ChooseClass, "mage", "c1")),
        ErrorCode::ClassRequirementNotMet
    );
    let level = snap.character.level;
    act_result(&fx, ActionId::ChooseClass, "warrior", "c2").unwrap();
    let snap = snapshot(&fx.store, fx.clock.clone(), Default::default())
        .await
        .unwrap();
    assert_eq!(snap.character.job, CharacterJob::Warrior);
    assert_eq!(snap.character.level, level);
    let table = Job::Warrior.growth();
    assert_eq!(
        snap.character.stats,
        derive(
            table.at_level(level).with_added(StatId::Vit, 3), // 시작 캐릭터의 배분 체력 +3
            None
        )
    );
    assert_eq!(
        code(act_result(&fx, ActionId::ChooseClass, "warrior", "c3")),
        ErrorCode::InvalidAction
    );
    let kinds = fx.store.run(|state| events(state)).await.unwrap();
    assert!(kinds.iter().any(|body| matches!(
        body,
        EventBody::ClassChosen {
            to: CharacterJob::Warrior
        }
    )));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_merchant_advance_needs_trade_sense_and_grants_haggling() {
    let fx = fixture();
    fx.store
        .run(|state| {
            state.character.job = Job::Scout;
            state.character.class_base = Some(Job::Scout);
        })
        .await
        .unwrap();
    assert_eq!(
        code(act_result(&fx, ActionId::AdvanceClass, "merchant", "a0")),
        ErrorCode::ClassRequirementNotMet
    );
    fx.store
        .run(|state| {
            state.character.discover_skill(SkillId::new("trade_sense"));
        })
        .await
        .unwrap();
    act_result(&fx, ActionId::AdvanceClass, "merchant", "a1").unwrap();
    let kinds = fx.store.run(|state| events(state)).await.unwrap();
    assert!(kinds.iter().any(|body| matches!(
        body,
        EventBody::ClassAdvanced {
            from: CharacterJob::Scout,
            to: CharacterJob::Merchant
        }
    )));
    assert!(kinds.iter().any(|body| matches!(
        body, EventBody::SkillDiscovered { skill } if skill.0 == "haggling"
    )));
}

#[test]
fn the_same_world_and_battle_give_the_same_skill_events() {
    let run = || {
        let mut state = fresh("orc_scout");
        play(&mut state, &[]);
        events(&state)
    };
    assert_eq!(run(), run());
}

#[test]
fn every_seed_skill_carries_the_client_icon_hash_and_the_snapshot_sends_it() {
    let mut state = fresh("wolf");
    state.character.discover_skill(skill("guard"));
    assert!(state.catalog.skills.iter().all(|def| {
        def.icon
            .as_ref()
            .is_some_and(|icon| icon.len() == 12 && icon.bytes().all(|b| b.is_ascii_hexdigit()))
    }));
    let defs = catalog_view(&state);
    assert_eq!(defs[0].icon.as_deref(), Some("55238e32b3c3"));
}

#[tokio::test]
async fn skills_do_not_grow_or_get_discovered_without_a_connection() {
    let f = fixture();
    let mut away = fresh("orc_scout");
    away.signal = ClientSignal::tracked(f.clock.clone());
    away.character.discover_skill(skill("guard"));
    away.character.skill_progress[0].counter = 9;
    let cast = (
        1,
        BattleCommand::UseSkill {
            skill: Ability::Guard,
            target: None,
        },
    );
    play(&mut away, &[cast]);
    assert!(discovered(&away).is_empty(), "접속이 없으면 발견도 없다");
    assert_eq!(away.character.skill_progress[0].counter, 9);
    assert!(!events(&away).iter().any(|body| matches!(
        body,
        EventBody::SkillMasteryUp { .. } | EventBody::SkillDiscovered { .. }
    )));
    // 같은 전투를 접속 신호가 있을 때 치르면 오른다.
    let mut here = fresh("orc_scout");
    here.signal = ClientSignal::tracked(f.clock.clone());
    here.signal.touch();
    play(&mut here, &[]);
    assert!(discovered(&here).contains(&"power_strike".to_owned()));
}
