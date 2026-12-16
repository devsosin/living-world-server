//! 성장 행동 (design/21): `choose_starting_weapon`·`choose_class`·`advance_class`.
//! 시작 무기는 직업을 정하지 않는다. 직업은 무기 숙련과 스킬이 요건을 채웠을 때만 후보가 되고, 고르는 것은 플레이어다.
//! 이벤트가 상태 변경을 확정하므로 이동 변경 경로(`Change`)를 거치지 않는다 (`bag` 과 같다).

use living_world_domain::character::{Character, ClassDef, Job};
use living_world_domain::ids::{ItemId, NpcId};
use living_world_domain::npc::ChoiceAction;
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, CharacterJob, ClassOption, EquipSlot,
    ErrorCode, EventBody, StartingWeaponOption,
};
use living_world_rules::class::{
    ClassChange, ClassError, StartingWeaponError, advance_class, advance_options, basic_options,
    choose_class, choose_starting_weapon, starting_weapons,
};
use serde_json::Value;

use super::change::Rejection;
use super::emit::emit;
use super::josa::{attach, eul_reul, euro};
use super::{effective, loot, recovery, skill_text, view};
use crate::clock::ClockReading;
use crate::world::types::WorldState;

/// 직업 요건 규칙 (`choose_class`·`advance_class`).
type ClassRule = fn(&[ClassDef], &Character, Job) -> Result<ClassChange, ClassError>;

/// 이 모듈이 처리하는 행동인가.
pub(super) fn handles(action: ActionId) -> bool {
    matches!(
        action,
        ActionId::ChooseStartingWeapon | ActionId::ChooseClass | ActionId::AdvanceClass
    )
}

/// 행동 하나를 확정하고 응답을 만든다. 거절이면 상태는 그대로다.
pub(super) fn apply(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<ActionAccepted, Rejection> {
    let target = request
        .target_id
        .as_deref()
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "target_id 가 필요하다"))?;
    // 최대치가 바뀔 수 있으니 회복분을 먼저 확정한다.
    recovery::commit(state, now.game_time);
    match request.action_id {
        ActionId::ChooseStartingWeapon => start_weapon(state, target)?,
        ActionId::ChooseClass => change_class(state, parse_job(target)?, choose_class)?,
        _ => change_class(state, parse_job(target)?, advance_class)?,
    }
    state.last_job += 1;
    Ok(ActionAccepted {
        action_job_id: ActionJobId(format!("job_{}", state.last_job)),
        game_start_seconds: None,
        game_end_seconds: None,
        real_duration_seconds: 0,
        state_version: state.state_version,
        available_actions: view::available_ids(state, now.game_time),
    })
}

fn start_weapon(state: &mut WorldState, target: &str) -> Result<(), Rejection> {
    let weapon = ItemId::new(target);
    let before = state.character.equipment.weapon.clone();
    let next = choose_starting_weapon(&state.character, &state.catalog.items, &weapon)
        .map_err(weapon_rejection)?;
    state.character = next;
    clamp_to_effective(state);
    let name = loot::item_name(state, &weapon);
    emit(
        state,
        format!(
            "{} 쥐었다. 이제 이 무기와 함께 모험한다.",
            attach(&name, eul_reul)
        ),
        EventBody::StartingWeaponChosen {
            weapon: weapon.clone(),
        },
    );
    state.append_event(
        format!("{name} 착용했다."),
        EventBody::EquipmentChanged {
            slot: EquipSlot::Weapon,
            from: before,
            to: Some(weapon),
        },
    );
    Ok(())
}

fn change_class(state: &mut WorldState, job: Job, rule: ClassRule) -> Result<(), Rejection> {
    let change = rule(&state.catalog.classes, &state.character, job).map_err(class_rejection)?;
    state.character = change.character;
    clamp_to_effective(state);
    let (from, to) = (
        CharacterJob::from(change.from),
        CharacterJob::from(change.to),
    );
    let (text, body) = if change.from == Job::Adventurer {
        (
            format!("{}의 길을 걷기로 했다.", job_label(to)),
            EventBody::ClassChosen { to },
        )
    } else {
        (
            format!(
                "{}에서 {} 한 걸음 나아갔다.",
                job_label(from),
                attach(job_label(to), euro)
            ),
            EventBody::ClassAdvanced { from, to },
        )
    };
    emit(state, text, body);
    if let Some(skill) = change.granted {
        state.append_event(
            skill_text::discovered(&skill),
            EventBody::SkillDiscovered { skill },
        );
    }
    Ok(())
}

/// NPC 대화 선택지에 묶인 행동을 평소 `choose_class`·`advance_class` 와 같은 검증으로 확정한다.
pub(super) fn apply_choice(
    state: &mut WorldState,
    now: ClockReading,
    action: ChoiceAction,
    npc: &NpcId,
) -> Result<(), Rejection> {
    recovery::commit(state, now.game_time);
    let (job, rule): (Job, ClassRule) = match action {
        ChoiceAction::ChooseClass { class } => (class, choose_class),
        ChoiceAction::AdvanceClass { class } => (class, advance_class),
        ChoiceAction::CompleteEvent { event } => return complete_event(state, npc, &event),
    };
    change_class(state, job, rule)
}

/// NPC 이벤트를 한 번 완료한다 (직업 요건 `event_completed` 가 읽는다). 이미 끝낸 이벤트는 선택지가 보이지 않으므로 거절한다.
fn complete_event(state: &mut WorldState, npc: &NpcId, event: &str) -> Result<(), Rejection> {
    if !state.character.complete_event(event) {
        return Err(Rejection::new(ErrorCode::InvalidAction, "이미 마친 일이다"));
    }
    let name = state
        .catalog
        .npc(npc)
        .map_or_else(|| npc.0.clone(), |def| def.name.clone());
    emit(
        state,
        format!("{name}의 일을 마쳤다."),
        EventBody::NpcEventCompleted {
            event_id: event.to_owned(),
            npc_id: npc.clone(),
        },
    );
    Ok(())
}

/// 능력치 곡선·장비가 바뀌어 최대치가 줄었으면 현재 HP·MP 를 깎는다.
fn clamp_to_effective(state: &mut WorldState) {
    let stats = effective::stats(state);
    state.character.clamp_to(stats);
}

fn parse_job(target: &str) -> Result<Job, Rejection> {
    serde_json::from_value::<CharacterJob>(Value::String(target.to_owned()))
        .map(Job::from)
        .map_err(|_| {
            Rejection::new(
                ErrorCode::ClassRequirementNotMet,
                "직업 요건을 채우지 못했다",
            )
        })
}

fn weapon_rejection(error: StartingWeaponError) -> Rejection {
    let code = match error {
        StartingWeaponError::AlreadyChosen => ErrorCode::StartingWeaponAlreadyChosen,
        StartingWeaponError::NotAStartingWeapon => ErrorCode::ItemNotFound,
        StartingWeaponError::BagFull => ErrorCode::BagFull,
    };
    Rejection::new(code, error.to_string())
}

fn class_rejection(error: ClassError) -> Rejection {
    let code = match error {
        ClassError::AlreadyChosen | ClassError::NoBaseClass => ErrorCode::InvalidAction,
        ClassError::RequirementNotMet => ErrorCode::ClassRequirementNotMet,
    };
    Rejection::new(code, error.to_string())
}

fn job_label(job: CharacterJob) -> &'static str {
    match job {
        CharacterJob::Adventurer => "모험가",
        CharacterJob::Warrior => "전사",
        CharacterJob::Mage => "마법사",
        CharacterJob::Scout => "정찰자",
        CharacterJob::Ranger => "사수",
        CharacterJob::Merchant => "상인",
        CharacterJob::Sentinel => "파수꾼",
    }
}

/// 지금 요청할 수 있는 성장 행동.
pub(super) fn available(state: &WorldState) -> Vec<ActionId> {
    let mut ids = Vec::new();
    if !state.character.starting_weapon_chosen {
        ids.push(ActionId::ChooseStartingWeapon);
    }
    if !basic_options(&state.catalog.classes, &state.character).is_empty() {
        ids.push(ActionId::ChooseClass);
    }
    if !advance_options(&state.catalog.classes, &state.character).is_empty() {
        ids.push(ActionId::AdvanceClass);
    }
    ids
}

/// 스냅샷 `starting_weapon_options`: 아직 고르지 않았을 때만.
pub(super) fn weapon_options(state: &WorldState) -> Vec<StartingWeaponOption> {
    if state.character.starting_weapon_chosen {
        return Vec::new();
    }
    starting_weapons(&state.catalog.items)
        .into_iter()
        .map(|(item, weapon_type)| StartingWeaponOption {
            item,
            weapon_type: weapon_type.into(),
        })
        .collect()
}

/// 스냅샷 `class_options`: 요건을 채운 후보만 (미충족 직업은 보이지 않는다).
pub(super) fn class_options(state: &WorldState) -> Vec<ClassOption> {
    let jobs = if state.character.job == Job::Adventurer {
        basic_options(&state.catalog.classes, &state.character)
    } else {
        advance_options(&state.catalog.classes, &state.character)
    };
    jobs.into_iter()
        .map(|job| ClassOption { job: job.into() })
        .collect()
}
