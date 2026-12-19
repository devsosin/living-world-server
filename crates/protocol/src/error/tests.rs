use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::unit::{Army, Unit, UnitKind, UnitStatus};
use living_world_rules::army::{ArmyCommandError, enlist};
use serde_json::Value;

use super::*;

#[test]
fn codes_map_to_design_http_statuses() {
    let table = [
        (ErrorCode::StaleStateVersion, "STALE_STATE_VERSION", 409),
        (
            ErrorCode::IdempotencyKeyConflict,
            "IDEMPOTENCY_KEY_CONFLICT",
            422,
        ),
        (ErrorCode::InvalidAction, "INVALID_ACTION", 422),
        (ErrorCode::NotAdjacent, "NOT_ADJACENT", 422),
        (ErrorCode::AlreadyMoving, "ALREADY_MOVING", 422),
        (ErrorCode::NotMoving, "NOT_MOVING", 422),
        (ErrorCode::SquadFull, "SQUAD_FULL", 422),
        (ErrorCode::TargetNotFound, "TARGET_NOT_FOUND", 404),
        (ErrorCode::BattleNotFound, "BATTLE_NOT_FOUND", 404),
        (ErrorCode::OutOfRange, "OUT_OF_RANGE", 422),
        (ErrorCode::OnCooldown, "ON_COOLDOWN", 422),
        (ErrorCode::NotEnoughMp, "NOT_ENOUGH_MP", 422),
        (ErrorCode::NotPlayerUnit, "NOT_PLAYER_UNIT", 422),
        (ErrorCode::NotTameable, "NOT_TAMEABLE", 422),
        (ErrorCode::BattleEnded, "BATTLE_ENDED", 409),
        (ErrorCode::Forbidden, "FORBIDDEN", 403),
        (ErrorCode::Unauthenticated, "UNAUTHENTICATED", 401),
        (ErrorCode::RateLimited, "RATE_LIMITED", 429),
    ];
    for (code, name, status) in table {
        assert_eq!(serde_json::to_value(code).unwrap(), Value::from(name));
        assert_eq!(code.http_status(), status);
    }
}

fn soldier(id: u64) -> Unit {
    Unit {
        id: EntityId(id),
        name: "u".into(),
        kind: UnitKind::Soldier,
        stats: Attributes {
            max_hp: 1,
            max_mp: 0,
            attack: 1,
            defense: 1,
            accuracy: 1,
            evasion: 1,
        },
        hp: 1,
        status: UnitStatus::Ready,
        growth: Default::default(),
        upkeep: Default::default(),
        sheet: Default::default(),
    }
}

#[test]
fn army_errors_map_to_codes() {
    use ArmyCommandError as E;
    let id = EntityId(1);
    assert_eq!(
        ErrorCode::from(&E::DuplicateUnit(id)),
        ErrorCode::InvalidAction
    );
    assert_eq!(
        ErrorCode::from(&E::NotInArmy(id)),
        ErrorCode::TargetNotFound
    );
    assert_eq!(
        ErrorCode::from(&E::NotPending(id)),
        ErrorCode::TargetNotFound
    );
    let full_army = (1..=8).fold(Army::empty(), |army, n| enlist(&army, soldier(n)).unwrap());
    let full = enlist(&full_army, soldier(9)).unwrap_err();
    assert_eq!(ErrorCode::from(&full), ErrorCode::SquadFull);
    assert_eq!(ErrorCode::from(&full).http_status(), 422);
}

#[test]
fn move_errors_map_to_codes() {
    use living_world_domain::ids::{LocationId, RouteId};
    use living_world_rules::movement::MoveError as E;
    let place = || LocationId::new("gate");
    let table = [
        (E::AlreadyMoving, ErrorCode::AlreadyMoving),
        (E::NotMoving, ErrorCode::NotMoving),
        (
            E::NotAdjacent {
                from: place(),
                to: place(),
            },
            ErrorCode::NotAdjacent,
        ),
        (E::UnknownLocation(place()), ErrorCode::TargetNotFound),
        (E::InCombat, ErrorCode::InvalidAction),
        (E::AlreadyArrived, ErrorCode::InvalidAction),
        (E::SameLocation(place()), ErrorCode::InvalidAction),
        (E::RouteBlocked(RouteId::new("r")), ErrorCode::InvalidAction),
        (E::InconsistentPosition, ErrorCode::InvalidAction),
    ];
    for (error, code) in table {
        assert_eq!(ErrorCode::from(&error), code);
    }
}

#[test]
fn phase2_codes_map_to_design_http_statuses() {
    let table = [
        (ErrorCode::BagFull, "BAG_FULL", 422),
        (ErrorCode::ItemNotFound, "ITEM_NOT_FOUND", 404),
        (ErrorCode::LevelTooLow, "LEVEL_TOO_LOW", 422),
        (ErrorCode::SlotMismatch, "SLOT_MISMATCH", 422),
        (ErrorCode::NotEnoughGold, "NOT_ENOUGH_GOLD", 422),
        (
            ErrorCode::PromoteConditionUnmet,
            "PROMOTE_CONDITION_UNMET",
            422,
        ),
        (ErrorCode::NotAtShop, "NOT_AT_SHOP", 422),
        (ErrorCode::NotAtTavern, "NOT_AT_TAVERN", 422),
        (ErrorCode::NotAtNpc, "NOT_AT_NPC", 422),
        (
            ErrorCode::NothingToInvestigate,
            "NOTHING_TO_INVESTIGATE",
            422,
        ),
        (ErrorCode::DungeonCooldown, "DUNGEON_COOLDOWN", 422),
        (ErrorCode::AlreadyInDungeon, "ALREADY_IN_DUNGEON", 422),
        (ErrorCode::NotInDungeon, "NOT_IN_DUNGEON", 422),
        (ErrorCode::RoomNotAvailable, "ROOM_NOT_AVAILABLE", 422),
        (
            ErrorCode::StartingWeaponAlreadyChosen,
            "STARTING_WEAPON_ALREADY_CHOSEN",
            422,
        ),
        (
            ErrorCode::SkillRequirementNotMet,
            "SKILL_REQUIREMENT_NOT_MET",
            422,
        ),
        (ErrorCode::SkillWeaponRequired, "SKILL_WEAPON_REQUIRED", 422),
        (
            ErrorCode::ClassRequirementNotMet,
            "CLASS_REQUIREMENT_NOT_MET",
            422,
        ),
    ];
    for (code, name, status) in table {
        assert_eq!(serde_json::to_value(code).unwrap(), Value::from(name));
        assert_eq!(code.http_status(), status);
    }
}
