use living_world_domain::EntityId;
use living_world_rules::actions::{ActionOption, Availability, CombatAction, CombatOption};
use living_world_rules::battle::{self as rules, Ability, CommandError};

use super::convert::setup;
use crate::battle::*;
use crate::error::ErrorCode;

fn option(action: CombatAction, availability: Availability) -> ActionOption {
    ActionOption::Combat(CombatOption {
        action,
        availability,
    })
}

fn fireball(target: u64) -> CombatAction {
    CombatAction::UseSkill {
        skill: Ability::Fireball,
        target: Some(EntityId(target)),
    }
}

/// 방패 방어 + 적 둘에 대한 화염구·포획 + 이동·자동 복귀 (rules 후보 순서).
fn sample_options() -> Vec<ActionOption> {
    let off = |e| Availability::Disabled(e);
    vec![
        option(
            CombatAction::UseSkill {
                skill: Ability::Guard,
                target: None,
            },
            Availability::Enabled,
        ),
        option(fireball(2), off(CommandError::OutOfRange)),
        option(fireball(3), off(CommandError::NotEnoughMp)),
        option(
            CombatAction::Tame {
                target: EntityId(2),
            },
            Availability::Enabled,
        ),
        option(
            CombatAction::Tame {
                target: EntityId(3),
            },
            off(CommandError::NotTameable),
        ),
        option(CombatAction::MoveUnit, Availability::Enabled),
        option(CombatAction::SetAuto, Availability::Enabled),
    ]
}

fn frame_with_candidates() -> BattleFrame {
    let (_, ticks) = rules::replay(setup(), &[]).unwrap();
    BattleFrame::from_tick(rules::BattleId(7), &ticks[1], Some(&ticks[0].units))
        .with_available_actions(&sample_options())
}

#[test]
fn move_and_auto_are_filtered_out() {
    let frame = frame_with_candidates();
    assert_eq!(frame.available_actions.len(), 3);
    assert!(frame.available_actions.iter().all(|c| matches!(
        c.action_id,
        CandidateAction::UseSkill | CandidateAction::Tame
    )));
}

#[test]
fn candidates_serialize_in_the_client_shape() {
    let frame = frame_with_candidates();
    let json = serde_json::to_value(&frame).unwrap();
    let list = json["available_actions"].as_array().unwrap();
    assert_eq!(list.len(), 3);
    assert_eq!(
        list[0],
        serde_json::json!({"action_id": "use_skill", "skill_id": "guard", "enabled": true})
    );
    // 화염구: 적 둘 모두 못 쓴다. 거리보다 MP 사유를 먼저 보인다.
    assert_eq!(
        list[1],
        serde_json::json!({"action_id": "use_skill", "skill_id": "fireball",
            "enabled": false, "reason": "NOT_ENOUGH_MP"})
    );
    // 포획: 쓸 수 있는 적만 targets 에 담긴다.
    assert_eq!(
        list[2],
        serde_json::json!({"action_id": "tame", "targets": [2], "enabled": true})
    );
}

#[test]
fn one_candidate_per_skill_whatever_the_foe_count() {
    let many: Vec<ActionOption> = (10..30)
        .map(|id| option(fireball(id), Availability::Enabled))
        .collect();
    let frame = frame_with_candidates().with_available_actions(&many);
    assert_eq!(frame.available_actions.len(), 1);
    assert_eq!(frame.available_actions[0].targets.len(), 20);
    assert!(frame.available_actions[0].enabled);
}

#[test]
fn cooldown_reason_uses_the_error_code() {
    let options = [option(
        fireball(2),
        Availability::Disabled(CommandError::OnCooldown),
    )];
    let candidate = BattleActionCandidate::from_rules(&options[0]).unwrap();
    assert_eq!(candidate.reason, Some(ErrorCode::OnCooldown));
    assert!(!candidate.enabled);
}

#[test]
fn empty_candidates_are_omitted_and_default_when_missing() {
    let (_, ticks) = rules::replay(setup(), &[]).unwrap();
    let frame = BattleFrame::from_tick(rules::BattleId(7), &ticks[1], None);
    let text = serde_json::to_string(&frame).unwrap();
    assert!(!text.contains("available_actions"));
    let back: BattleFrame = serde_json::from_str(&text).unwrap();
    assert!(back.available_actions.is_empty());
    let full = frame_with_candidates();
    let back: BattleFrame = serde_json::from_str(&serde_json::to_string(&full).unwrap()).unwrap();
    assert_eq!(back, full);
}

#[test]
fn frame_with_candidates_stays_small() {
    let bytes = serde_json::to_string(&BattleMessage::BattleFrame(frame_with_candidates()))
        .unwrap()
        .len();
    println!("프레임 크기(후보 3개, 2 유닛): {bytes} 바이트");
    assert!(bytes < 800, "후보 3개 프레임이 {bytes} 바이트");
}
