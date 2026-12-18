//! NPC 의뢰 (SRV-178, design/08·09, D-106 D): 대화 선택지로 제안·수락하고, 진행은 확정 이벤트가 올린다.
//! 제안 조건(역할·레벨·한 번에 하나·한 번씩·쿨다운)과 목표·보상은 서버 표(`rules::quest`)가 정한다. AI 는 조건을 통과한
//! 템플릿 중 하나와 문구를 **힌트**로 보낼 뿐이고(`apply_hint`), 힌트가 없거나 틀리면 표의 첫 후보와 템플릿 문구로 진행한다.
//! 수락·완료는 평소 행동처럼 `state_version` 을 올리고, 보상은 골드뿐이며 완료 이벤트와 함께 들어간다.

use living_world_ai_client::check_staging;
use living_world_domain::ids::ItemId;
use living_world_domain::item::ItemStack;
use living_world_domain::npc::NpcDef;
use living_world_domain::time::GameTime;
use living_world_protocol::{
    AiLayer, BattleResult, ErrorCode, EventBody, ItemSource, LineSource, QuestOfferProposal,
    QuestView, StateVersion,
};
use living_world_rules::affinity::stage_of;
use living_world_rules::quest::{
    COOLDOWN_SECONDS, Conditions, PART_TIME_DAILY_JOBS, QuestEvent, QuestKind, QuestTemplate,
    counts, day_of, eligible, offer_text_ok, part_time_gold, template,
};
use living_world_rules::training::{grant_hidden, open_stage};
use thiserror::Error;

use super::change::Rejection;
use super::emit::emit;
use super::{affinity, loot, stage};
use crate::world::errors::WorldError;
use crate::world::repository::WorldStore;
use crate::world::types::{QuestHint, WorldState};

/// 시작 노드에 더하는 선택지: 할 일이 있는지 묻는다.
pub(super) const ASK: &str = "quest_ask";
pub(super) const ASK_LABEL: &str = "도울 만한 일이 있나?";
pub(super) const ACCEPT: &str = "quest_accept";
pub(super) const ACCEPT_LABEL: &str = "맡겠다.";
pub(super) const DECLINE: &str = "quest_decline";
pub(super) const DECLINE_LABEL: &str = "지금은 어렵다.";
/// 제안 줄 노드 (NPC 정의에 없는 서버 노드).
pub(super) const OFFER_NODE: &str = "quest_offer";
const ACCEPTED_LINE: &str = "좋다. 부탁한다.";
const DECLINED_LINE: &str = "알겠다. 마음이 서면 다시 찾아와라.";

/// 허수아비 진행 문구를 내는 간격 (타): 타격마다 이벤트를 내지 않는다.
const DUMMY_PROGRESS_STEP: u32 = 25;

/// 힌트를 받아들이지 않은 이유. 상태는 그대로다.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum QuestReject {
    #[error("unknown_npc")]
    UnknownNpc,
    #[error("unknown_template")]
    UnknownTemplate,
    /// 그 NPC 의 역할이 이 템플릿을 맡길 수 없다.
    #[error("not_a_giver")]
    NotAGiver,
    #[error("invalid_text")]
    InvalidText,
}

/// 지금 열 수 있는 제안: 템플릿과 문구와 그 출처.
pub(super) struct Offer {
    pub template: &'static QuestTemplate,
    pub text: String,
    pub source: LineSource,
}

/// 의뢰 진행을 올리는 사건 (이벤트가 기록되기 전에 본문에서 뽑는다: 본문을 복제하지 않으려고 필요한 값만 담는다).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::world) enum Trigger {
    BattleWon,
    Arrived(String),
    /// 던전 정복 (던전 ID).
    DungeonCleared(String),
    /// 접속 중 허수아비 타격 한 번.
    DummyHit,
}

/// 그 NPC 가 지금 제안할 수 있는 템플릿 (조건 통과분, 표 순서).
fn candidates(state: &WorldState, npc: &NpcDef, now: GameTime) -> Vec<&'static QuestTemplate> {
    let character = &state.character;
    let window_open = open_stage(
        &state.catalog.training_stages,
        stage::location(state),
        character.level,
    )
    .is_some();
    let conditions = Conditions {
        level: character.level,
        log: &character.quests,
        now,
        window_open,
        affinity: &character.affinity,
    };
    eligible(&npc.id, npc.role, &conditions)
}

/// 시작 노드에 `quest_ask` 를 보일 것인가 (AI 와 무관하게 서버 조건만 본다).
pub(super) fn ask_available(state: &WorldState, npc: &NpcDef, now: GameTime) -> bool {
    !candidates(state, npc, now).is_empty()
}

/// 제안을 만든다: AI 힌트가 조건을 통과한 템플릿이면 그 템플릿과 AI 문구, 아니면 표의 첫 후보와 템플릿 문구.
pub(super) fn offer(state: &WorldState, npc: &NpcDef, now: GameTime) -> Option<Offer> {
    let open = candidates(state, npc, now);
    let hinted = state.dialogue.hints.get(&npc.id).and_then(|hint| {
        open.iter()
            .find(|t| t.id == hint.template)
            .map(|t| (*t, hint))
    });
    match hinted {
        Some((template, hint)) => Some(Offer {
            template,
            text: hint.text.clone(),
            source: LineSource::Ai,
        }),
        None => open.first().map(|template| Offer {
            template,
            text: template.offer.to_owned(),
            source: LineSource::Template,
        }),
    }
}

/// 의뢰를 맡는다. 제안 때와 같은 조건을 다시 본다 (그 사이 바뀌었으면 거절).
pub(super) fn accept(
    state: &mut WorldState,
    npc: &NpcDef,
    template_id: &str,
    now: GameTime,
) -> Result<(), Rejection> {
    let template = candidates(state, npc, now)
        .into_iter()
        .find(|template| template.id == template_id)
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "지금은 맡길 수 없는 일이다"))?;
    state
        .character
        .quests
        .accept(template.id, &npc.id, template.goal);
    state.dialogue.hints.remove(&npc.id);
    emit(
        state,
        format!("{}의 일을 맡았다: {}.", npc.name, template.title),
        EventBody::QuestAccepted {
            quest_id: template.id.to_owned(),
            title: template.title.to_owned(),
            npc_id: npc.id.clone(),
            goal: template.goal,
        },
    );
    Ok(())
}

/// 거절한다: 그 NPC 의 제안이 쿨다운에 들어간다.
pub(super) fn decline(state: &mut WorldState, npc: &NpcDef, now: GameTime) {
    state
        .character
        .quests
        .cool_down(&npc.id, GameTime(now.0 + COOLDOWN_SECONDS));
    state.dialogue.hints.remove(&npc.id);
}

/// 수락·거절 뒤 NPC 가 하는 마무리 말 (템플릿).
pub(super) fn closing(accepted: bool) -> &'static str {
    if accepted {
        ACCEPTED_LINE
    } else {
        DECLINED_LINE
    }
}

/// 스냅샷 `quests`: 진행 중인 의뢰. 아르바이트는 반복 가능 여부와 하루 한도·오늘 끝낸 건수도 싣는다.
pub(super) fn views(state: &WorldState, now: GameTime) -> Vec<QuestView> {
    state
        .character
        .quests
        .active
        .iter()
        .filter_map(|active| {
            let template = template(&active.template)?;
            Some(QuestView {
                quest_id: active.template.clone(),
                title: template.title.to_owned(),
                npc_id: active.npc.clone(),
                progress: active.progress,
                goal: active.goal,
                repeatable: template.part_time,
                daily_limit: template.part_time.then_some(PART_TIME_DAILY_JOBS),
                done_today: template
                    .part_time
                    .then(|| state.character.quests.part_time_today(day_of(now)).0),
            })
        })
        .collect()
}

/// 이 이벤트가 의뢰 진행을 올릴 수 있는 사건인가. 의뢰 이벤트 자신은 아니다 (재귀 방지).
pub(in crate::world) fn trigger(body: &EventBody) -> Option<Trigger> {
    match body {
        EventBody::BattleEnded(end) if matches!(end.result, BattleResult::Victory { .. }) => {
            Some(Trigger::BattleWon)
        }
        EventBody::MoveCompleted {
            location: Some(location),
            ..
        } => Some(Trigger::Arrived(location.0.clone())),
        EventBody::DungeonCleared { dungeon_id, .. } => {
            Some(Trigger::DungeonCleared(dungeon_id.0.clone()))
        }
        _ => None,
    }
}

/// 접속 중 허수아비 타격 한 번이 `dummy_hits` 의뢰를 올린다 (활동 처리가 접속·따라잡기를 확인하고 부른다).
pub(super) fn dummy_hit(state: &mut WorldState) {
    observe(state, Some(Trigger::DummyHit));
}

/// 확정된 사건이 진행 중 의뢰를 한 칸 올리면 `quest_progressed` 를, 끝나면 보상과 `quest_completed` 를 낸다.
pub(in crate::world) fn observe(state: &mut WorldState, trigger: Option<Trigger>) {
    let Some(trigger) = trigger else {
        return;
    };
    if state.character.quests.active.is_empty() {
        return;
    }
    let event = match &trigger {
        Trigger::BattleWon => QuestEvent::BattleWon,
        Trigger::Arrived(place) => QuestEvent::Arrived(place),
        Trigger::DungeonCleared(dungeon) => QuestEvent::DungeonCleared(dungeon),
        Trigger::DummyHit => QuestEvent::DummyHit,
    };
    let givers: Vec<_> = state
        .character
        .quests
        .active
        .iter()
        .map(|active| (active.template.clone(), active.npc.clone()))
        .collect();
    let moved = state.character.quests.advance(
        |active| template(&active.template).is_some_and(|template| counts(template.kind, event)),
        |id| template(id).is_some_and(|template| template.part_time),
    );
    for (quest_id, progress, goal, finished) in moved {
        let Some(template) = template(&quest_id) else {
            continue;
        };
        if !finished {
            progressed(state, template, quest_id, progress, goal);
            continue;
        }
        let giver = givers
            .iter()
            .find(|(id, _)| *id == quest_id)
            .map(|(_, npc)| npc.0.clone());
        complete(state, template, giver.as_deref());
    }
}

/// 진행 한 칸: 허수아비 의뢰는 25타마다만 이벤트를 내고 그 사이에는 상태 버전만 올린다.
fn progressed(
    state: &mut WorldState,
    template: &QuestTemplate,
    quest_id: String,
    progress: u32,
    goal: u32,
) {
    if matches!(template.kind, QuestKind::DummyHits)
        && !progress.is_multiple_of(DUMMY_PROGRESS_STEP)
    {
        state.state_version = StateVersion(state.state_version.0 + 1);
        return;
    }
    emit(
        state,
        format!("{}: {progress}/{goal}", template.title),
        EventBody::QuestProgressed {
            quest_id,
            progress,
            goal,
        },
    );
}

/// 의뢰 완료: 골드(아르바이트는 하루 한도까지)·아이템·숨은 점수·호감도를 주고 `quest_completed` 를 낸다.
/// 숨은 점수는 이벤트·문장에 나오지 않는다.
fn complete(state: &mut WorldState, template: &QuestTemplate, giver: Option<&str>) {
    let now = state.activity_time;
    let gold = if template.part_time {
        part_time_gold(&state.character.quests, now, template.reward_gold)
    } else {
        template.reward_gold
    };
    if template.part_time {
        state.character.quests.record_part_time(day_of(now), gold);
    }
    state.character.gold = state.character.gold.saturating_add(gold);
    let items: Vec<(ItemId, u32)> = template
        .reward_items
        .iter()
        .map(|(id, count)| (ItemId::new(*id), *count))
        .collect();
    let stage_npc = template.unlock.map(|unlock| unlock.npc).or(giver);
    if template.reward_hidden > 0
        && let Some(stage) = stage_npc
            .and_then(|npc| stage_of(&state.catalog.training_stages, npc))
            .cloned()
    {
        grant_hidden(&mut state.character, &stage, template.reward_hidden);
    }
    let bond_event = (template.grants_affinity)
        .then(|| affinity::job(state, giver, day_of(now)))
        .flatten();
    let mut text = format!("{}을(를) 마쳤다. {gold}골드를 받았다.", template.title);
    if !template.reward_note.is_empty() {
        text.push(' ');
        text.push_str(template.reward_note);
    }
    emit(
        state,
        text,
        EventBody::QuestCompleted {
            quest_id: template.id.to_owned(),
            title: template.title.to_owned(),
            reward_gold: gold,
            reward_items: items
                .iter()
                .map(|(item, count)| ItemStack {
                    item: item.clone(),
                    count: *count,
                })
                .collect(),
        },
    );
    loot::settle_drops(state, &items, ItemSource::Quest);
    if let Some((text, body)) = bond_event {
        state.append_event(text, body);
    }
}

/// 월드 액터에서 힌트를 적용한다.
///
/// # Errors
/// 월드 액터가 멈췄을 때. 거절은 `Ok(Err(..))` 다.
pub(in crate::world) async fn apply(
    store: &WorldStore,
    proposal: QuestOfferProposal,
) -> Result<Result<(), QuestReject>, WorldError> {
    store.run(move |state| apply_hint(state, &proposal)).await
}

/// ai-worker 가 보낸 의뢰 힌트를 검증해 받아들인다 (조건은 제안이 열릴 때 다시 본다). 거절은 Individual 폴백으로 센다.
pub(in crate::world) fn apply_hint(
    state: &mut WorldState,
    proposal: &QuestOfferProposal,
) -> Result<(), QuestReject> {
    let result = check(state, proposal);
    match &result {
        Ok(()) => {
            state.dialogue.hints.insert(
                proposal.npc_id.clone(),
                QuestHint {
                    template: proposal.template_id.clone(),
                    text: proposal.text.trim().to_owned(),
                },
            );
            tracing::info!(npc = %proposal.npc_id.0, template = %proposal.template_id, "AI 의뢰 힌트를 받아들였다");
        }
        Err(reason) => {
            state.ai.record_fallback(AiLayer::Individual);
            tracing::info!(npc = %proposal.npc_id.0, %reason, "AI 의뢰 힌트를 거절했다");
        }
    }
    result
}

fn check(state: &WorldState, proposal: &QuestOfferProposal) -> Result<(), QuestReject> {
    let npc = state
        .catalog
        .npc(&proposal.npc_id)
        .ok_or(QuestReject::UnknownNpc)?;
    let template = template(&proposal.template_id).ok_or(QuestReject::UnknownTemplate)?;
    if !template.givers.contains(&npc.role) {
        return Err(QuestReject::NotAGiver);
    }
    if !offer_text_ok(template, &proposal.text) {
        return Err(QuestReject::InvalidText);
    }
    // 연출 서술과 같은 사실 검사로 한 번 더 (템플릿에 없는 숫자 금지).
    check_staging(template.offer, &proposal.text).map_err(|_| QuestReject::InvalidText)
}
