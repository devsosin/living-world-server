//! 규칙 기반 NPC 대화 (SRV-172, design/08·21, D-106 D): `talk_npc`·`dialogue_choose`·`dialogue_end`.
//! 대화는 읽기 전용이다: 대사 이벤트는 월드 상태 버전을 올리지 않고, 상태를 바꾸는 것은 선택지에 묶인 허용 행동
//! (`choose_class`·`advance_class`)뿐이며 평소 행동과 같은 요건 검증을 거친다. 행동이 거절되면 대화는 그 자리에 남는다.
//! 같은 선택을 되풀이해도 한 번만 처리하고(멱등), 대화 세션은 저장하지 않는다.

use living_world_domain::character::{Job, SECONDS_PER_DAY};
use living_world_domain::ids::NpcId;
use living_world_domain::npc::{ChoiceAction, DialogueNode, NpcDef, START_NODE};
use living_world_domain::time::GameTime;
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, DialogueChoiceView, DialogueOutcome,
    DialogueText, ErrorCode, EventBody, EventSeq, LineSource, OpenDialogue,
};
use living_world_rules::class::{advance_options, basic_options};
use living_world_rules::dialogue::{self, DialogueError};

use super::change::Rejection;
use super::{affinity, growth, npc, quest, view};
use crate::clock::ClockReading;
use crate::world::types::{ActiveDialogue, LastChoice, OpenOffer, WorldState};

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
        ActionId::TalkNpc => talk(state, now, target)?,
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

fn talk(state: &mut WorldState, now: ClockReading, npc_id: &str) -> Result<(), Rejection> {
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
    affinity::first_talk(state, &def.id, now.game_time.0 / SECONDS_PER_DAY);
    let id = format!("dlg_{}", state.last_job + 1);
    state.dialogue.active = Some(ActiveDialogue {
        id: id.clone(),
        npc: def.id.clone(),
        node: start.id.clone(),
        line_seq: None,
        offer: None,
    });
    say(state, now.game_time, &id, &def, start);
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
    if quest_choice(state, now, dialogue_id, &def, &active, choice_id)? {
        return Ok(());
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
            say(state, now.game_time, dialogue_id, &def, next);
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

/// 의뢰 선택지(SRV-178)를 처리한다: 시작 노드의 `quest_ask`, 제안 노드의 `quest_accept`·`quest_decline`. 처리했으면 `true`.
/// 그 밖의 선택은 일반 대화 트리가 맡는다. 거절되면 대화는 그 자리에 남는다.
fn quest_choice(
    state: &mut WorldState,
    now: ClockReading,
    dialogue_id: &str,
    def: &NpcDef,
    active: &ActiveDialogue,
    choice_id: &str,
) -> Result<bool, Rejection> {
    let on_start = active.node == START_NODE && choice_id == quest::ASK;
    let on_offer = active.node == quest::OFFER_NODE
        && (choice_id == quest::ACCEPT || choice_id == quest::DECLINE);
    if !on_start && !on_offer {
        return Ok(false);
    }
    if on_start {
        let offer = quest::offer(state, def, now.game_time)
            .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "지금은 맡길 일이 없다"))?;
        remember(state, dialogue_id, active, choice_id);
        if let Some(open) = state.dialogue.active.as_mut() {
            open.node = quest::OFFER_NODE.to_owned();
            open.offer = Some(OpenOffer {
                template: offer.template.id.to_owned(),
                text: offer.text.clone(),
                source: offer.source,
            });
        }
        let choices = offer_choices();
        say_text(state, dialogue_id, def, &offer.text, offer.source, choices);
        return Ok(true);
    }
    let template = active
        .offer
        .as_ref()
        .map(|offer| offer.template.clone())
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "열려 있는 제안이 없다"))?;
    let accepted = choice_id == quest::ACCEPT;
    if accepted {
        quest::accept(state, def, &template, now.game_time)?;
    } else {
        quest::decline(state, def, now.game_time);
    }
    remember(state, dialogue_id, active, choice_id);
    say_text(
        state,
        dialogue_id,
        def,
        quest::closing(accepted),
        LineSource::Template,
        Vec::new(),
    );
    Ok(true)
}

/// 방금 처리한 선택을 멱등 기준으로 남긴다.
fn remember(state: &mut WorldState, dialogue_id: &str, active: &ActiveDialogue, choice_id: &str) {
    state.dialogue.last_choice = Some(LastChoice {
        dialogue_id: dialogue_id.to_owned(),
        from_node: active.node.clone(),
        choice_id: choice_id.to_owned(),
    });
}

fn offer_choices() -> Vec<DialogueChoiceView> {
    vec![
        DialogueChoiceView {
            choice_id: quest::ACCEPT.to_owned(),
            label: quest::ACCEPT_LABEL.to_owned(),
        },
        DialogueChoiceView {
            choice_id: quest::DECLINE.to_owned(),
            label: quest::DECLINE_LABEL.to_owned(),
        },
    ]
}

fn allowed_actions(state: &WorldState) -> AllowedActions {
    AllowedActions {
        basic: basic_options(&state.catalog.classes, &state.character),
        advance: advance_options(&state.catalog.classes, &state.character),
        done: state.character.completed_events.clone(),
    }
}

/// 스냅샷 `dialogue`: 열려 있는 대화의 지금 노드 대사와 선택지 (대화가 없으면 `None`).
pub(super) fn open_view(state: &WorldState, now: GameTime) -> Option<OpenDialogue> {
    let active = state.dialogue.active.as_ref()?;
    let def = state.catalog.npc(&active.npc)?;
    if let (Some(offer), true) = (&active.offer, active.node == quest::OFFER_NODE) {
        return Some(OpenDialogue {
            dialogue_id: active.id.clone(),
            npc_id: def.id.clone(),
            line: current_line(state, active.line_seq, &offer.text, offer.source),
            choices: offer_choices(),
        });
    }
    let node = def.node(&active.node)?;
    Some(OpenDialogue {
        dialogue_id: active.id.clone(),
        npc_id: def.id.clone(),
        line: current_line(
            state,
            active.line_seq,
            &node_text(state, def, node),
            LineSource::Template,
        ),
        choices: node_choices(state, def, node, now),
    })
}

/// 지금 보여 줄 대사: 그 줄에 AI 대사가 입혀졌으면 그것, 아니면 기본 문구 (AI 가 늦거나 실패하면 기본 문구가 남는다).
fn current_line(
    state: &WorldState,
    seq: Option<EventSeq>,
    base: &str,
    source: LineSource,
) -> DialogueText {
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
            text: base.to_owned(),
            source,
        },
    }
}

/// 노드에서 지금 보이는 선택지. 시작 노드에는 서버 조건을 통과한 NPC 에게 의뢰 선택지(`quest_ask`)가 더해진다
/// (끝내는 선택지 앞에).
fn node_choices(
    state: &WorldState,
    def: &NpcDef,
    node: &DialogueNode,
    now: GameTime,
) -> Vec<DialogueChoiceView> {
    let allowed = allowed_actions(state);
    let offered = dialogue::offered(node, |action| allowed.permits(action));
    let mut views: Vec<DialogueChoiceView> = offered
        .iter()
        .map(|choice| DialogueChoiceView {
            choice_id: choice.id.clone(),
            label: choice.label.clone(),
        })
        .collect();
    if node.id == START_NODE && quest::ask_available(state, def, now) {
        let at = offered
            .iter()
            .position(|choice| choice.next.is_none() && choice.action.is_none())
            .unwrap_or(views.len());
        views.insert(
            at,
            DialogueChoiceView {
                choice_id: quest::ASK.to_owned(),
                label: quest::ASK_LABEL.to_owned(),
            },
        );
    }
    views
}

/// 노드의 대사: 시작 노드는 호감도 구간의 인사 대사가 있으면 그것이다 (낯선 사이는 시작 노드 그대로, design/35 D-155 B).
fn node_text(state: &WorldState, def: &NpcDef, node: &DialogueNode) -> String {
    let greeting = (node.id == START_NODE)
        .then(|| affinity::band(state, &def.id))
        .flatten()
        .and_then(|band| def.greeting(band));
    greeting.unwrap_or(&node.text).to_owned()
}

/// 노드의 대사와 보이는 선택지를 `dialogue_line` 으로 남긴다. 선택지가 없으면 이어서 대화를 끝낸다.
fn say(
    state: &mut WorldState,
    now: GameTime,
    dialogue_id: &str,
    def: &NpcDef,
    node: &DialogueNode,
) {
    let choices = node_choices(state, def, node, now);
    let text = node_text(state, def, node);
    say_text(
        state,
        dialogue_id,
        def,
        &text,
        LineSource::Template,
        choices,
    );
}

/// 대사 한 줄을 `dialogue_line` 으로 남기고 열린 대화의 `line_seq` 를 맞춘다. 선택지가 없으면 이어서 대화를 끝낸다.
fn say_text(
    state: &mut WorldState,
    dialogue_id: &str,
    def: &NpcDef,
    text: &str,
    source: LineSource,
    choices: Vec<DialogueChoiceView>,
) {
    let ends = choices.is_empty();
    state.append_event(
        format!("{}: {text}", def.name),
        EventBody::DialogueLine {
            dialogue_id: dialogue_id.to_owned(),
            npc_id: def.id.clone(),
            line: DialogueText {
                text: text.to_owned(),
                source,
            },
            choices,
            ends,
            tone: affinity::band(state, &def.id),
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
