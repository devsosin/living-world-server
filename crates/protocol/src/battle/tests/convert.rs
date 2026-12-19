use living_world_domain::EntityId;
use living_world_domain::attributes::Attributes;
use living_world_domain::character::Job;
use living_world_domain::ids::MonsterSpeciesId;
use living_world_domain::item as domain;
use living_world_domain::map::BattleTerrain;
use living_world_domain::unit::Tactic;
use living_world_rules::battle as rules;
use living_world_rules::capture::TameProfile;

use crate::battle::*;
use crate::item::WeaponType;

fn participant(id: u64, side: rules::Side, player: bool) -> rules::BattleParticipant {
    let stats = Attributes {
        max_hp: 30,
        max_mp: 10,
        attack: 9,
        defense: 2,
        accuracy: 20,
        evasion: 0,
    };
    rules::BattleParticipant {
        id: EntityId(id),
        side,
        is_player_character: player,
        stats,
        hp: stats.max_hp,
        mp: stats.max_mp,
        tactic: Tactic::default(),
        tame: None,
        taming_skill: 0,
        bounty: rules::Bounty {
            experience: 5,
            gold: 3,
            boss: false,
            drops: Vec::new(),
            member_drops: vec![],
        },
    }
}

pub(super) fn setup() -> rules::BattleSetup {
    rules::BattleSetup::new(
        rules::BattleId(7),
        11,
        vec![
            participant(1, rules::Side::Allied, true),
            participant(2, rules::Side::Hostile, false),
        ],
    )
}

#[test]
fn start_info_carries_static_data_from_state() {
    let state = rules::start_battle(setup()).unwrap();
    let info = BattleStartInfo::from(&state);
    assert_eq!(info.battle_id, BattleId(7));
    assert_eq!((info.map.width, info.map.height), (48.0, 32.0));
    assert_eq!((info.tick_ms, info.max_ticks), (200, 150));
    assert_eq!(info.units.len(), 2);
    assert!(info.units[0].is_player && info.units[0].side == BattleSide::Allied);
    assert_eq!(info.units[1].max_hp, 30);
}

#[test]
fn frames_follow_ticks_and_end_with_result() {
    let (_, ticks) = rules::replay(setup(), &[]).unwrap();
    let id = rules::BattleId(7);
    let mut previous: Option<&[rules::UnitFrame]> = None;
    let mut frames = Vec::new();
    for tick in &ticks {
        frames.push(BattleFrame::from_tick(id, tick, previous));
        previous = Some(&tick.units);
    }
    assert_eq!(frames[0].tick, 1);
    assert_eq!(
        frames[0].units[0].state,
        UnitState::Idle,
        "첫 틱은 비교 대상이 없다"
    );
    assert_eq!(frames[1].units[0].state, UnitState::Moving);
    assert!(frames.iter().any(|f| !f.events.is_empty()));
    let last = ticks.last().unwrap();
    let end = BattleEndInfo::from_tick(id, last, &[]).expect("끝난 틱");
    assert_eq!(end.tick, last.tick);
    assert_eq!(
        end.result,
        BattleResult::from(last.outcome.as_ref().unwrap())
    );
    assert!(BattleEndInfo::from_tick(id, &ticks[0], &[]).is_none());
}

#[test]
fn positions_are_rounded_to_two_decimals() {
    let (_, ticks) = rules::replay(setup(), &[]).unwrap();
    let frame = BattleFrame::from_tick(rules::BattleId(7), &ticks[1], Some(&ticks[0].units));
    for unit in &frame.units {
        for value in unit.pos {
            assert_eq!(value, (value * 100.0).round() / 100.0);
        }
    }
}

#[test]
fn snapshot_has_current_tick_and_no_events() {
    let mut state = rules::start_battle(setup()).unwrap();
    rules::step(&mut state, &[]).unwrap();
    let snapshot = BattleSnapshot::from(&state);
    assert_eq!(snapshot.frame.tick, 1);
    assert!(snapshot.frame.events.is_empty());
    assert_eq!(snapshot.start.units.len(), snapshot.frame.units.len());
}

#[test]
fn compact_frame_stays_small() {
    let (_, ticks) = rules::replay(setup(), &[]).unwrap();
    let frame = BattleFrame::from_tick(rules::BattleId(7), &ticks[1], Some(&ticks[0].units));
    let bytes = serde_json::to_string(&BattleMessage::BattleFrame(frame)).unwrap();
    assert!(bytes.len() < 250, "2 유닛 프레임이 {} 바이트", bytes.len());
}

#[test]
fn skill_use_and_cooldowns_reach_the_frame() {
    let mut state = rules::start_battle(setup()).unwrap();
    let target = state.units[1].id;
    let cast = rules::BattleCommand::UseSkill {
        skill: rules::Ability::Fireball,
        target: Some(target),
    };
    state.units[0].mp = 30;
    state.units[0].position = rules::Vec2::new(5.0, 8.0);
    state.units[1].position = rules::Vec2::new(8.0, 8.0);
    let result = rules::step(&mut state, &[(1, cast)]).unwrap();
    let frame = BattleFrame::from_tick(rules::BattleId(7), &result, None);
    assert_eq!(frame.units[0].state, UnitState::Casting);
    assert_eq!(
        frame.units[0].cd,
        vec![Cooldown {
            skill: "fireball".into(),
            ticks: rules::constants::FIREBALL_COOLDOWN_TICKS - 1,
        }]
    );
    assert!(frame.events.iter().any(|e| matches!(
        e,
        FrameEvent::SkillUsed { skill, .. } if skill == "fireball"
    )));
    let snapshot = BattleSnapshot::from(&state);
    assert_eq!(snapshot.frame.units[0].cd, frame.units[0].cd);
}

#[test]
fn tame_attempts_are_framed_with_their_result() {
    let event = rules::BattleEvent::TameAttempted {
        unit: EntityId(1),
        target: EntityId(2),
        success: true,
    };
    assert_eq!(
        FrameEvent::from_rules(&event),
        FrameEvent::TameAttempted {
            unit: EntityId(1),
            target: EntityId(2),
            success: true,
        }
    );
}

#[test]
fn a_tamed_monster_is_carried_into_the_end_info() {
    let tame = rules::BattleCommand::Tame {
        target: EntityId(2),
    };
    // 성공률 상한이 95% 라서 시드를 바꿔 가며 성공하는 전투를 찾는다.
    let (state, tick) = (0..50)
        .find_map(|seed| {
            let mut p = setup();
            p.seed = seed;
            p.participants[1].tame = Some(TameProfile {
                species: Some(MonsterSpeciesId::new("wolf")),
                base_rate: 5.0,
                resistance: 0.0,
            });
            let mut state = rules::start_battle(p).unwrap();
            let player = state.units[0].position;
            state.units[1].position = rules::Vec2::new(player.x + 1.0, player.y);
            let tick = rules::step(&mut state, &[(1, tame)]).unwrap();
            (!state.tamed().is_empty()).then_some((state, tick))
        })
        .expect("some seed tames");
    let frame = BattleFrame::from_tick(rules::BattleId(7), &tick, None);
    assert!(
        frame
            .events
            .iter()
            .any(|e| matches!(e, FrameEvent::TameAttempted { success: true, .. }))
    );
    let end = BattleEndInfo::from_tick(rules::BattleId(7), &tick, state.tamed()).expect("끝난 틱");
    assert_eq!(end.tamed.len(), 1);
    assert_eq!((end.tamed[0].id, end.tamed[0].hp), (EntityId(2), 30));
    let json = serde_json::to_value(&end).unwrap();
    assert_eq!(json["tamed"][0]["species"], "wolf");
}

#[test]
fn a_withdrawn_unit_reaches_frames_and_the_end_info_records() {
    let mut p = setup();
    let mut wolf = participant(3, rules::Side::Allied, false);
    wolf.hp = 5;
    p.participants.push(wolf);
    let mut state = rules::start_battle(p).unwrap();
    state.units[2].fleeing = true;
    let mut ticks = Vec::new();
    while !state.is_finished() {
        ticks.push(rules::step(&mut state, &[]).unwrap());
    }
    let wd = state.units[2].withdrawn_at.expect("withdrew");
    let tick = &ticks[wd as usize - 1];
    let frame = BattleFrame::from_tick(rules::BattleId(7), tick, None);
    assert!(
        frame
            .events
            .contains(&FrameEvent::Withdrew { unit: EntityId(3) })
    );
    assert_eq!(frame.units[2].state, UnitState::Withdrawn);
    let last = ticks.last().unwrap();
    let end = BattleEndInfo::from_tick(rules::BattleId(7), last, state.tamed()).unwrap();
    let json = serde_json::to_value(&end).unwrap();
    assert_eq!(json["unit_records"][2]["withdrawn"], true);
    assert_eq!(json["unit_records"][2]["withdrawn_tick"], wd);
    assert_eq!(json["unit_records"][2]["injured"], false);
    assert_eq!(json["unit_records"][2]["side"], "allied");
    assert!(json["unit_records"][0].get("withdrawn_tick").is_none());
    let snapshot = BattleSnapshot::from(&state);
    assert_eq!(snapshot.frame.units[2].state, UnitState::Withdrawn);
}

#[test]
fn a_fleeing_unit_is_shown_as_fleeing_in_frames_and_snapshots() {
    let mut state = rules::start_battle(setup()).unwrap();
    state.units[1].fleeing = true;
    let result = rules::step(&mut state, &[]).unwrap();
    let frame = BattleFrame::from_tick(rules::BattleId(7), &result, None);
    assert_eq!(frame.units[1].state, UnitState::Fleeing);
    assert_ne!(frame.units[0].state, UnitState::Fleeing);
    let snapshot = BattleSnapshot::from(&state);
    assert_eq!(snapshot.frame.units[1].state, UnitState::Fleeing);
    let json = serde_json::to_value(&frame).unwrap();
    assert_eq!(json["units"][1]["state"], "fleeing");
}

#[test]
fn start_info_carries_looks_only_when_the_setup_has_them() {
    let mut with_looks = setup();
    with_looks.looks = vec![(
        living_world_domain::EntityId(1),
        rules::UnitLook {
            species: None,
            job: Some(Job::Adventurer),
            weapon_type: Some(domain::WeaponType::Staff),
            mercenary: false,
        },
    )];
    let info = BattleStartInfo::from(&rules::start_battle(with_looks).unwrap());
    let look = info.units[0].appearance.as_ref().unwrap();
    assert_eq!(look.weapon_type, Some(WeaponType::Staff));
    assert_eq!(look.mercenary, None);
    assert!(info.units[1].appearance.is_none());
    let json = serde_json::to_value(&info.units[1]).unwrap();
    assert!(json.get("appearance").is_none());
}

#[test]
fn a_monster_skill_is_framed_as_unit_skill_used_with_the_tick() {
    let event = rules::BattleEvent::SkillUsed {
        unit: EntityId(3),
        skill: rules::Ability::PackHunt,
        target: Some(EntityId(2)),
        damage: 0,
    };
    assert_eq!(
        FrameEvent::from_rules_at(&event, 20),
        FrameEvent::UnitSkillUsed {
            unit: EntityId(3),
            skill: "pack_hunt".to_owned(),
            target: Some(EntityId(2)),
            tick: 20,
            damage: 0,
        }
    );
    // 플레이어 스킬은 그대로 `skill_used` 다.
    let fireball = rules::BattleEvent::SkillUsed {
        unit: EntityId(1),
        skill: rules::Ability::Fireball,
        target: Some(EntityId(2)),
        damage: 9,
    };
    assert!(matches!(
        FrameEvent::from_rules_at(&fireball, 20),
        FrameEvent::SkillUsed { damage: 9, .. }
    ));
}

/// 떠오르는 숫자: 스킬 피해는 `damage`, 회복은 `healed` 로 오고, 피해 0 은 생략한다.
#[test]
fn floating_numbers_come_as_numbers_not_text() {
    let healed = FrameEvent::from_rules(&rules::BattleEvent::Healed {
        unit: EntityId(1),
        target: EntityId(2),
        amount: 7,
        target_hp: 40,
    });
    assert_eq!(
        serde_json::to_value(&healed).unwrap(),
        serde_json::json!({"type": "healed", "unit": 1, "target": 2, "amount": 7, "target_hp": 40})
    );
    let guard = FrameEvent::from_rules(&rules::BattleEvent::SkillUsed {
        unit: EntityId(1),
        skill: rules::Ability::Guard,
        target: None,
        damage: 0,
    });
    assert!(
        serde_json::to_value(&guard)
            .unwrap()
            .get("damage")
            .is_none()
    );
    let strike = FrameEvent::from_rules(&rules::BattleEvent::SkillUsed {
        unit: EntityId(1),
        skill: rules::Ability::PowerStrike,
        target: Some(EntityId(2)),
        damage: 12,
    });
    assert_eq!(serde_json::to_value(&strike).unwrap()["damage"], 12);
}

#[test]
fn setting_terrain_is_optional_on_the_wire() {
    let state = rules::start_battle(setup()).unwrap();
    let info = BattleStartInfo::from(&state);
    assert_eq!(info.setting, None);
    let json = serde_json::to_value(&info).unwrap();
    assert!(json.get("setting").is_none());
    // 필드가 없는 옛 JSON 도 읽힌다.
    let old: BattleStartInfo = serde_json::from_value(json).unwrap();
    assert_eq!(old, info);

    let mut with_terrain = setup();
    with_terrain.terrain = Some(BattleTerrain::TradeRoad);
    let info = BattleStartInfo::from(&rules::start_battle(with_terrain).unwrap());
    let json = serde_json::to_value(&info).unwrap();
    assert_eq!(
        json["setting"],
        serde_json::json!({"terrain": "trade_road"})
    );
    assert_eq!(
        serde_json::from_value::<BattleStartInfo>(json).unwrap(),
        info
    );
}

#[test]
fn the_boss_part_of_the_victory_experience_is_carried_and_omitted_when_zero() {
    use crate::battle::end::BattleResult;
    let reward = rules::BattleReward {
        experience: 38,
        boss_experience: 30,
        gold: 0,
        drops: Vec::new(),
    };
    let result = BattleResult::from(&rules::BattleOutcome::Victory(reward.clone()));
    let json = serde_json::to_value(&result).unwrap();
    assert_eq!(json["experience"], 38);
    assert_eq!(json["boss_experience"], 30);
    let plain = BattleResult::from(&rules::BattleOutcome::Victory(rules::BattleReward {
        boss_experience: 0,
        ..reward
    }));
    assert!(
        serde_json::to_value(&plain)
            .unwrap()
            .get("boss_experience")
            .is_none()
    );
    let old: BattleResult =
        serde_json::from_str(r#"{"type":"victory","experience":5,"gold":1,"drops":[]}"#).unwrap();
    assert_eq!(
        old,
        BattleResult::Victory {
            experience: 5,
            boss_experience: 0,
            gold: 1,
            drops: Vec::new()
        }
    );
}
