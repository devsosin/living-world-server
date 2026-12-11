use living_world_domain::EntityId;
use living_world_rules::battle::{self as rules, BattleCommand};

use crate::battle::*;
use crate::error::ErrorCode;

#[test]
fn shape_validation_rejects_bad_coordinates_and_empty_skill() {
    let bad_points = [(f64::NAN, 1.0), (1.0, f64::INFINITY), (-0.5, 2.0)];
    for (x, y) in bad_points {
        let input = BattleInput::MoveUnit { to: Point { x, y } };
        assert_eq!(input.validate_shape(), Err(ErrorCode::InvalidAction));
    }
    let blank = BattleInput::UseSkill {
        skill_id: "  ".into(),
        target_id: None,
    };
    assert_eq!(blank.validate_shape(), Err(ErrorCode::InvalidAction));
}

#[test]
fn shape_validation_accepts_well_formed_inputs() {
    let inputs = [
        BattleInput::MoveUnit {
            to: Point { x: 0.0, y: 3.5 },
        },
        BattleInput::UseSkill {
            skill_id: "fireball".into(),
            target_id: Some(EntityId(2)),
        },
        BattleInput::Tame {
            target_id: EntityId(2),
        },
        BattleInput::SetAuto,
    ];
    assert!(inputs.iter().all(|i| i.validate_shape().is_ok()));
}

#[test]
fn inputs_map_to_core_commands() {
    let moved = BattleInput::MoveUnit {
        to: Point { x: 4.0, y: 2.5 },
    };
    assert_eq!(
        moved.to_rules_command(),
        Ok(BattleCommand::MoveUnit {
            to: rules::Vec2::new(4.0, 2.5)
        })
    );
    let fireball = BattleInput::UseSkill {
        skill_id: "fireball".into(),
        target_id: Some(EntityId(2)),
    };
    assert_eq!(
        fireball.to_rules_command(),
        Ok(BattleCommand::UseSkill {
            skill: rules::Ability::Fireball,
            target: Some(EntityId(2))
        })
    );
    let tame = BattleInput::Tame {
        target_id: EntityId(2),
    };
    assert_eq!(
        tame.to_rules_command(),
        Ok(BattleCommand::Tame {
            target: EntityId(2)
        })
    );
    assert_eq!(
        BattleInput::SetAuto.to_rules_command(),
        Ok(BattleCommand::ResumeAuto)
    );
}

#[test]
fn unknown_and_tame_skill_ids_are_invalid_actions() {
    for id in ["meteor", "tame", "Fireball"] {
        let input = BattleInput::UseSkill {
            skill_id: id.into(),
            target_id: None,
        };
        assert_eq!(input.to_rules_command(), Err(ErrorCode::InvalidAction));
    }
}

#[test]
fn command_errors_map_to_the_contract_codes() {
    let pairs = [
        (rules::CommandError::BattleEnded, ErrorCode::BattleEnded),
        (rules::CommandError::NotPlayerUnit, ErrorCode::NotPlayerUnit),
        (rules::CommandError::NotEnoughMp, ErrorCode::NotEnoughMp),
        (rules::CommandError::OnCooldown, ErrorCode::OnCooldown),
        (rules::CommandError::OutOfRange, ErrorCode::OutOfRange),
        (
            rules::CommandError::InvalidTarget,
            ErrorCode::TargetNotFound,
        ),
        (rules::CommandError::NotTameable, ErrorCode::InvalidAction),
    ];
    for (error, code) in pairs {
        assert_eq!(ErrorCode::from(error), code);
    }
}
