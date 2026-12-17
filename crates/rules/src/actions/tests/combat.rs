//! 전투 중 후보: 버튼 활성 조건과 비활성 사유.

use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::time::GameTime;
use living_world_domain::unit::{Army, PendingTamed, Tactic};

use crate::actions::*;
use crate::battle::{
    Ability, BattleId, BattleParticipant, BattleSetup, BattleState, Bounty, CommandError, Side,
    Vec2, start_battle, step,
};
use crate::capture::TameProfile;
use crate::state::Engagement;
use crate::tests::{character_at, line_map};

const FOE: EntityId = EntityId(2);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Player,
    Tameable,
    Other,
}

fn participant(id: u64, side: Side, role: Role) -> BattleParticipant {
    let stats = Attributes {
        max_hp: 100,
        max_mp: 30,
        attack: 10,
        defense: 2,
        accuracy: 10,
        evasion: 0,
    };
    BattleParticipant {
        id: EntityId(id),
        side,
        is_player_character: role == Role::Player,
        stats,
        hp: 100,
        mp: 30,
        tactic: Tactic::default(),
        tame: (role == Role::Tameable).then_some(TameProfile {
            species: None,
            base_rate: 0.3,
            resistance: 0.0,
        }),
        taming_skill: 0,
        bounty: Bounty::default(),
    }
}

/// 플레이어(1), 포획 가능 적(2), 포획 불가 적(3). 적은 플레이어에게서 `distance` 떨어져 있다.
fn battle(distance: f64) -> BattleState {
    let setup = BattleSetup::new(
        BattleId(1),
        1,
        vec![
            participant(1, Side::Allied, Role::Player),
            participant(2, Side::Hostile, Role::Tameable),
            participant(3, Side::Hostile, Role::Other),
        ],
    );
    let mut state = start_battle(setup).unwrap();
    let player = Vec2::new(5.0, 8.0);
    state.units[0].position = player;
    state.units[1].position = Vec2::new(player.x + distance, player.y);
    state.units[2].position = Vec2::new(player.x + distance, player.y + 1.0);
    state
}

fn combat(battle: Option<&BattleState>) -> Vec<CombatOption> {
    let (map, army, character) = (line_map(), Army::empty(), character_at("a"));
    let pending = PendingTamed::empty();
    let ctx = ActionContext {
        map: &map,
        character: &character,
        army: &army,
        pending: &pending,
        engagement: Engagement::InCombat,
        battle,
        now: GameTime(0),
    };
    available_actions(&ctx)
        .into_iter()
        .map(|o| match o {
            ActionOption::Combat(option) => option,
            other => panic!("전투 중에는 전투 후보만: {other:?}"),
        })
        .collect()
}

fn find(options: &[CombatOption], action: CombatAction) -> Availability {
    options
        .iter()
        .find(|o| o.action == action)
        .unwrap_or_else(|| panic!("{action:?} 후보가 없다"))
        .availability
}

fn skill(skill: Ability, target: Option<EntityId>) -> CombatAction {
    CombatAction::UseSkill { skill, target }
}

#[test]
fn without_a_battle_state_there_is_nothing_to_offer() {
    assert!(combat(None).is_empty());
}

#[test]
fn lists_guard_fireball_tame_per_foe_then_move_and_auto() {
    let state = battle(1.0);
    let actions: Vec<_> = combat(Some(&state)).into_iter().map(|o| o.action).collect();
    let foe3 = EntityId(3);
    assert_eq!(
        actions,
        vec![
            skill(Ability::Guard, None),
            skill(Ability::Fireball, Some(FOE)),
            skill(Ability::Fireball, Some(foe3)),
            CombatAction::Tame { target: FOE },
            CombatAction::Tame { target: foe3 },
            CombatAction::MoveUnit,
            CombatAction::SetAuto,
        ]
    );
}

#[test]
fn tame_is_enabled_only_when_close_tameable_and_ready() {
    let tame = CombatAction::Tame { target: FOE };
    let mut state = battle(1.5);
    assert_eq!(find(&combat(Some(&state)), tame), Availability::Enabled);
    let not_tameable = CombatAction::Tame {
        target: EntityId(3),
    };
    assert_eq!(
        find(&combat(Some(&state)), not_tameable),
        Availability::Disabled(CommandError::NotTameable)
    );
    state.units[0].cooldowns.start(Ability::Tame, 4);
    assert_eq!(
        find(&combat(Some(&state)), tame),
        Availability::Disabled(CommandError::OnCooldown)
    );
    let far = battle(4.0);
    assert_eq!(
        find(&combat(Some(&far)), tame),
        Availability::Disabled(CommandError::OutOfRange)
    );
}

#[test]
fn skill_buttons_show_why_they_are_disabled() {
    let mut state = battle(8.0);
    let fireball = skill(Ability::Fireball, Some(FOE));
    assert_eq!(
        find(&combat(Some(&state)), fireball),
        Availability::Disabled(CommandError::OutOfRange)
    );
    state.units[1].position = Vec2::new(8.0, 8.0);
    assert_eq!(find(&combat(Some(&state)), fireball), Availability::Enabled);
    state.units[0].mp = 11;
    assert_eq!(
        find(&combat(Some(&state)), fireball),
        Availability::Disabled(CommandError::NotEnoughMp)
    );
    state.units[0].cooldowns.start(Ability::Guard, 9);
    assert_eq!(
        find(&combat(Some(&state)), skill(Ability::Guard, None)),
        Availability::Disabled(CommandError::OnCooldown)
    );
}

#[test]
fn move_and_auto_are_always_enabled_while_fighting() {
    let state = battle(8.0);
    let options = combat(Some(&state));
    assert_eq!(
        find(&options, CombatAction::MoveUnit),
        Availability::Enabled
    );
    assert_eq!(find(&options, CombatAction::SetAuto), Availability::Enabled);
}

#[test]
fn defeated_foes_get_no_buttons_and_a_finished_battle_none() {
    let mut state = battle(1.0);
    state.units[1].hp = 0;
    let options = combat(Some(&state));
    assert!(options.iter().all(|o| !matches!(
        o.action,
        CombatAction::Tame { target } if target == FOE
    )));
    state.units[2].hp = 0;
    let ended = step(&mut state, &[]).unwrap();
    assert!(ended.outcome.is_some());
    assert!(combat(Some(&state)).is_empty());
}
