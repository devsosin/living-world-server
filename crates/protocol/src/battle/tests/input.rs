use living_world_domain::EntityId;
use living_world_rules::battle::BattleCommand;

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
fn only_set_auto_maps_to_a_core_command_for_now() {
    assert_eq!(
        BattleInput::SetAuto.to_rules_command(),
        Some(BattleCommand::ResumeAuto)
    );
    let tame = BattleInput::Tame {
        target_id: EntityId(2),
    };
    assert_eq!(tame.to_rules_command(), None);
}
