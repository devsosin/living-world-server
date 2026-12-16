//! 규칙 기반 NPC 대화 (SRV-172, design/08·21, D-106 D): `talk_npc`·`dialogue_choose`·`dialogue_end`.
//! 대화는 읽기 전용이다: 대사 이벤트는 월드 상태 버전을 올리지 않고, 상태를 바꾸는 것은 선택지에 묶인 허용 행동
//! (`choose_class`·`advance_class`)뿐이며 평소 행동과 같은 요건 검증을 거친다. 행동이 거절되면 대화는 그 자리에 남는다.
//! 같은 선택을 되풀이해도 한 번만 처리하고(멱등), 대화 세션은 저장하지 않는다.

use living_world_domain::character::Job;
use living_world_domain::ids::NpcId;
use living_world_domain::npc::{ChoiceAction, DialogueNode, NpcDef};
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, DialogueChoiceView, DialogueOutcome,
    DialogueText, ErrorCode, EventBody, EventSeq, LineSource, OpenDialogue,
};
use living_world_rules::class::{advance_options, basic_options};
use living_world_rules::dialogue::{self, DialogueError};

use super::change::Rejection;
use super::{growth, npc, view};
use crate::clock::ClockReading;
use crate::world::types::{ActiveDialogue, LastChoice, WorldState};

/// 지금 고를 수 있는 직업 행동 (요건을 채운 후보).
struct AllowedActions {
    basic: Vec<Job>,
    advance: Vec<Job>,
    /// 이미 마친 NPC 이벤트 (끝낸 이벤트의 선택지는 다시 보이지 않는다).
    done: Vec<String>,
}

impl AllowedActions {
    fn permits(&self, action: &ChoiceAction) -> bool {
        match action {
            ChoiceAction::ChooseClass { class } => self.basic.contains(class),
            ChoiceAction::AdvanceClass { class } => self.advance.contains(class),
            ChoiceAction::CompleteEvent { event } => !self.done.contains(event),
        }
    }
}

/// 이 모듈이 처리하는 행동인가.
pub(super) fn handles(action: ActionId) -> bool {
    matches!(
        action,
        ActionId::TalkNpc | ActionId::DialogueChoose | ActionId::DialogueEnd
    )
}

/// 지금 요청할 수 있는 대화 행동: 말을 걸 NPC 가 있으면 `talk_npc`, 대화가 열려 있으면 선택·종료.
pub(super) fn available(state: &WorldState) -> Vec<ActionId> {
    let mut ids = Vec::new();
    let can_talk = npc::can_talk(state)
        && npc::place(state).is_some_and(|place| state.catalog.npcs_at(place).next().is_some());
    if can_talk {
        ids.push(ActionId::TalkNpc);
    }
    if state.dialogue.active.is_some() {
        ids.push(ActionId::DialogueChoose);
        ids.push(ActionId::DialogueEnd);
    }
    ids
}

/// 행동 하나를 처리하고 응답을 만든다. 거절이면 상태는 그대로다.
pub(super) fn apply(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<ActionAccepted, Rejection> {
    let target = request
        .target_id
        .as_deref()
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "target_id 가 필요하다"))?;
    match request.action_id {
        ActionId::TalkNpc => talk(state, target)?,
        ActionId::DialogueChoose => choose(state, now, target, request.choice_id.as_deref())?,
        _ => end(state, target)?,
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

fn talk(state: &mut WorldState, npc_id: &str) -> Result<(), Rejection> {
    let def = state
        .catalog
        .npc(&NpcId::new(npc_id))
        .cloned()
        .ok_or_else(|| Rejection::new(ErrorCode::TargetNotFound, "그런 NPC 는 없다"))?;
    if npc::place(state) != Some(&def.location) {
        return Err(Rejection::new(
            ErrorCode::NotAtNpc,
            "그 NPC 는 이 장소에 없다",
        ));
    }
    if !npc::can_talk(state) {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            "지금은 말을 걸 수 없다",
        ));
    }
    let start = dialogue::start(&def)
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "대화가 준비되지 않았다"))?;
    // 다른 대화가 열려 있으면 먼저 닫는다.
    if let Some(open) = state.dialogue.active.clone() {
        close(state, &open.id, DialogueOutcome::Interrupted);
    }
    let id = format!("dlg_{}", state.last_job + 1);
    state.dialogue.active = Some(ActiveDialogue {
        id: id.clone(),
        npc: def.id.clone(),
        node: start.id.clone(),
        line_seq: None,
    });
    say(state, &id, &def, start);
    Ok(())
}

fn choose(
    state: &mut WorldState,
    now: ClockReading,
    dialogue_id: &str,
    choice_id: Option<&str>,
) -> Result<(), Rejection> {
    let choice_id = choice_id
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "choice_id 가 필요하다"))?;
    let active = state
        .dialogue
        .active
        .clone()
        .filter(|a| a.id == dialogue_id);
    // 이미 처리한 선택의 되풀이는 아무것도 바꾸지 않는다.
    let repeated = state.dialogue.last_choice.as_ref().is_some_and(|last| {
        last.dialogue_id == dialogue_id
            && last.choice_id == choice_id
            && active.as_ref().is_none_or(|a| a.node != last.from_node)
    });
    if repeated {
        return Ok(());
    }
    let active = active
        .ok_or_else(|| Rejection::new(ErrorCode::TargetNotFound, "열려 있는 대화가 아니다"))?;
    let def = state
        .catalog
        .npc(&active.npc)
        .cloned()
        .ok_or_else(|| Rejection::new(ErrorCode::TargetNotFound, "그런 NPC 는 없다"))?;
    if npc::place(state) != Some(&def.location) {
        return Err(Rejection::new(
            ErrorCode::NotAtNpc,
            "그 NPC 는 이 장소에 없다",
        ));
    }
    if !npc::can_talk(state) {
        return Err(Rejection::new(
            ErrorCode::InvalidAction,
            "지금은 대화할 수 없다",
        ));
    }
    let allowed = allowed_actions(state);
    let step = dialogue::advance(&def, &active.node, choice_id, |action| {
        allowed.permits(action)
    })
    .map_err(|error| match error {
        DialogueError::UnknownNode | DialogueError::ChoiceNotOffered => {
            Rejection::new(ErrorCode::InvalidAction, error.to_string())
        }
    })?;
    // 행동에 묶인 선택지는 평소 행동과 같은 검증으로 확정한다. 거절되면 대화는 그 자리에 남는다.
    if let Some(action) = step.choice.action.clone() {
        growth::apply_choice(state, now, action, &def.id)?;
    }
    state.dialogue.last_choice = Some(LastChoice {
        dialogue_id: dialogue_id.to_owned(),
        from_node: active.node.clone(),
        choice_id: choice_id.to_owned(),
    });
    match step.next {
        Some(next) => {
            if let Some(open) = state.dialogue.active.as_mut() {
                open.node.clone_from(&next.id);
            }
            say(state, dialogue_id, &def, next);
        }
        None => close(state, dialogue_id, DialogueOutcome::Completed),
    }
    Ok(())
}

fn end(state: &mut WorldState, dialogue_id: &str) -> Result<(), Rejection> {
    if state
        .dialogue
        .active
        .as_ref()
        .is_some_and(|open| open.id == dialogue_id)
    {
        close(state, dialogue_id, DialogueOutcome::Left);
        return Ok(());
    }
    if state.dialogue.last_closed.as_deref() == Some(dialogue_id) {
        return Ok(());
    }
    Err(Rejection::new(
        ErrorCode::TargetNotFound,
        "열려 있는 대화가 아니다",
    ))
}

fn allowed_actions(state: &WorldState) -> AllowedActions {
    AllowedActions {
        basic: basic_options(&state.catalog.classes, &state.character),
        advance: advance_options(&state.catalog.classes, &state.character),
        done: state.character.completed_events.clone(),
    }
}

/// 스냅샷 `dialogue`: 열려 있는 대화의 지금 노드 대사와 선택지 (대화가 없으면 `None`).
pub(super) fn open_view(state: &WorldState) -> Option<OpenDialogue> {
    let active = state.dialogue.active.as_ref()?;
    let def = state.catalog.npc(&active.npc)?;
    let node = def.node(&active.node)?;
    Some(OpenDialogue {
        dialogue_id: active.id.clone(),
        npc_id: def.id.clone(),
        line: current_line(state, active.line_seq, node),
        choices: choice_views(node, &allowed_actions(state)),
    })
}

/// 지금 보여 줄 대사: 그 줄에 AI 대사가 입혀졌으면 그것, 아니면 템플릿 (AI 가 늦거나 실패하면 템플릿이 남는다).
fn current_line(state: &WorldState, seq: Option<EventSeq>, node: &DialogueNode) -> DialogueText {
    let staged = seq
        .and_then(|seq| state.events.get(seq))
        .and_then(|event| event.staging.as_ref())
        .filter(|staging| staging.source == LineSource::Ai);
    match staged {
        Some(staging) => DialogueText {
            text: staging.text.clone(),
            source: LineSource::Ai,
        },
        None => DialogueText {
            text: node.text.clone(),
            source: LineSource::Template,
        },
    }
}

fn choice_views(node: &DialogueNode, allowed: &AllowedActions) -> Vec<DialogueChoiceView> {
    dialogue::offered(node, |action| allowed.permits(action))
        .into_iter()
        .map(|choice| DialogueChoiceView {
            choice_id: choice.id.clone(),
            label: choice.label.clone(),
        })
        .collect()
}

/// 노드의 대사와 보이는 선택지를 `dialogue_line` 으로 남긴다. 선택지가 없으면 이어서 대화를 끝낸다.
fn say(state: &mut WorldState, dialogue_id: &str, def: &NpcDef, node: &DialogueNode) {
    let allowed = allowed_actions(state);
    let choices = choice_views(node, &allowed);
    let ends = choices.is_empty();
    state.append_event(
        format!("{}: {}", def.name, node.text),
        EventBody::DialogueLine {
            dialogue_id: dialogue_id.to_owned(),
            npc_id: def.id.clone(),
            line: DialogueText {
                text: node.text.clone(),
                source: LineSource::Template,
            },
            choices,
            ends,
        },
    );
    let seq = state.events.last_seq();
    if let Some(open) = state
        .dialogue
        .active
        .as_mut()
        .filter(|open| open.id == dialogue_id)
    {
        open.line_seq = Some(seq);
    }
    if ends {
        close(state, dialogue_id, DialogueOutcome::Completed);
    }
}

/// 대화를 닫고 `dialogue_ended` 를 남긴다.
fn close(state: &mut WorldState, dialogue_id: &str, outcome: DialogueOutcome) {
    state.dialogue.active = None;
    state.dialogue.last_closed = Some(dialogue_id.to_owned());
    state.append_event(
        "대화가 끝났다.".to_owned(),
        EventBody::DialogueEnded {
            dialogue_id: dialogue_id.to_owned(),
            outcome: Some(outcome),
        },
    );
}
