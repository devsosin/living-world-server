//! 직업 제안 (SRV-173, design/21 "직업 획득 경로", D-113): 서버가 요건(`rules::class::open_offers`)을 이벤트가 확정될
//! 때마다 다시 평가해 제안 목록(`WorldState::offers`)을 유지한다. **시간 제한이 없다**: 제안은 캐릭터가 다른 직업으로
//! 바뀌어 요건을 더는 맞추지 못할 때만 빠진다. 새 제안은 시스템 알림(`class_offer_available`)으로, 빠진 제안은
//! `class_offer_withdrawn` 으로 알린다. 제안을 고르는 길은 평소 `choose_class`·`advance_class`(같은 요건 검증)뿐이다.
//! 목록은 저장되고, 옛 저장본은 복원 때 한 번 다시 평가한다. 문구는 템플릿이고 특정 작품의 이름·내용은 쓰지 않는다.

use living_world_domain::character::{ClassKind, ClassRequirement, Job, class_def};
use living_world_domain::ids::NpcId;
use living_world_domain::npc::ChoiceAction;
use living_world_protocol::{
    CharacterJob, ClassOffer, ClassOfferSource, EventBody, LOCKED_CLASS_NAME, LineSource,
    LockedClassKind, LockedClassOffer,
};
use living_world_rules::class::{OpenOffer, locked_options, open_offers};

use super::josa::{attach, euro};
use crate::world::types::WorldState;

/// 철회 알림 문구.
const WITHDRAWN_TEXT: &str = "제안이 사라졌다.";

/// 스냅샷 `locked_class_offers`: 요건을 못 채운 직업의 존재만 "???" 로 보인다 (G-2). 이름·ID·요건은 싣지 않는다.
pub(super) fn locked_view(state: &WorldState) -> Vec<LockedClassOffer> {
    let (mut basic, mut advanced) = (0, 0);
    locked_options(&state.catalog.classes, &state.character)
        .into_iter()
        .filter_map(|kind| {
            let (kind, slot, label) = match kind {
                ClassKind::Basic => (LockedClassKind::Basic, &mut basic, "basic"),
                ClassKind::Advanced => (LockedClassKind::Advanced, &mut advanced, "advanced"),
                ClassKind::Starting => return None,
            };
            let offer_id = format!("locked_{label}_{slot}");
            *slot += 1;
            Some(LockedClassOffer {
                offer_id,
                kind,
                name: LOCKED_CLASS_NAME.to_owned(),
            })
        })
        .collect()
}

/// 이 이벤트 뒤에 제안을 다시 평가하는가: 제안·대화 이벤트 자신은 제외한다 (재귀·소음 방지).
pub(in crate::world) fn reevaluates(body: &EventBody) -> bool {
    !matches!(
        body,
        EventBody::ClassOfferAvailable { .. }
            | EventBody::ClassOfferWithdrawn { .. }
            | EventBody::DialogueLine { .. }
            | EventBody::DialogueEnded { .. }
    )
}

/// 제안 목록을 지금 캐릭터에 맞춘다: 요건을 잃은 제안은 철회하고 새로 열린 제안은 알린다.
pub(in crate::world) fn reconcile(state: &mut WorldState) {
    let open = open_offers(&state.catalog.classes, &state.character);
    let wanted: Vec<ClassOffer> = open.iter().map(|offer| build(state, *offer)).collect();
    let withdrawn: Vec<ClassOffer> = state
        .offers
        .iter()
        .filter(|held| !wanted.iter().any(|w| w.offer_id == held.offer_id))
        .cloned()
        .collect();
    let added: Vec<ClassOffer> = wanted
        .iter()
        .filter(|w| !state.offers.iter().any(|held| held.offer_id == w.offer_id))
        .cloned()
        .collect();
    if withdrawn.is_empty() && added.is_empty() {
        return;
    }
    state.offers = wanted;
    for offer in withdrawn {
        state.append_event(
            WITHDRAWN_TEXT.to_owned(),
            EventBody::ClassOfferWithdrawn {
                offer_id: offer.offer_id,
            },
        );
    }
    for offer in added {
        let text = notice(state, &offer);
        state.append_event(
            text.clone(),
            EventBody::ClassOfferAvailable {
                offer_id: offer.offer_id,
                class_id: offer.class_id,
                source: offer.source,
                text,
                source_kind: LineSource::Template,
            },
        );
    }
}

/// 열린 제안 하나를 와이어 모양으로: 이벤트 요건이 있는 직업은 이벤트(부여한 NPC 를 함께), 기본 직업은 그 직업을
/// 제안하는 NPC(없으면 자각), 그 밖의 전직은 자각.
fn build(state: &WorldState, offer: OpenOffer) -> ClassOffer {
    let (source, from_npc_id) = match event_giver(state, offer.job) {
        Some(npc) => (ClassOfferSource::Event, Some(npc)),
        None => match (offer.kind == ClassKind::Basic)
            .then(|| offering_npc(state, offer.job))
            .flatten()
        {
            Some(npc) => (ClassOfferSource::Npc, Some(npc)),
            None => (ClassOfferSource::Realization, None),
        },
    };
    let class_id = CharacterJob::from(offer.job);
    ClassOffer {
        offer_id: format!("offer_{}_{}", source_label(source), job_key(class_id)),
        class_id,
        source,
        from_npc_id,
    }
}

/// 이벤트 요건을 가진 직업이면 그 이벤트를 끝내 주는 NPC (ID 순 첫 번째).
fn event_giver(state: &WorldState, job: Job) -> Option<NpcId> {
    let def = class_def(&state.catalog.classes, job)?;
    def.requirements
        .iter()
        .find_map(|requirement| match requirement {
            ClassRequirement::EventCompleted { event } => find_npc(
                state,
                |action| matches!(action, ChoiceAction::CompleteEvent { event: id } if id == event),
            ),
            _ => None,
        })
}

/// 그 직업을 대화 선택지로 제안하는 NPC (ID 순 첫 번째).
fn offering_npc(state: &WorldState, job: Job) -> Option<NpcId> {
    find_npc(
        state,
        |action| matches!(action, ChoiceAction::ChooseClass { class } if *class == job),
    )
}

fn find_npc(state: &WorldState, wanted: impl Fn(&ChoiceAction) -> bool) -> Option<NpcId> {
    state
        .catalog
        .npcs
        .iter()
        .find(|npc| {
            npc.dialogue
                .iter()
                .flat_map(|node| &node.choices)
                .any(|choice| choice.action.as_ref().is_some_and(&wanted))
        })
        .map(|npc| npc.id.clone())
}

fn notice(state: &WorldState, offer: &ClassOffer) -> String {
    let job = job_name(state, offer.class_id);
    match offer.source {
        ClassOfferSource::Npc => {
            let npc = offer
                .from_npc_id
                .as_ref()
                .and_then(|id| state.catalog.npc(id))
                .map_or("교관", |npc| npc.name.as_str());
            format!("{job}의 길이 열렸다. {npc}에게 이야기를 들어 보자.")
        }
        ClassOfferSource::Realization => {
            format!("문득 깨달았다. {job}의 길이 열렸다. 전직이 가능합니다.")
        }
        ClassOfferSource::Event => {
            format!(
                "특별한 인연이 닿았다. {} 전직이 가능합니다.",
                attach(&job, euro)
            )
        }
    }
}

fn job_name(state: &WorldState, job: CharacterJob) -> String {
    state
        .catalog
        .classes
        .iter()
        .find(|def| CharacterJob::from(def.id) == job)
        .map_or_else(|| job_key(job).to_owned(), |def| def.name.clone())
}

fn source_label(source: ClassOfferSource) -> &'static str {
    match source {
        ClassOfferSource::Npc => "npc",
        ClassOfferSource::Realization => "realization",
        ClassOfferSource::Event => "event",
    }
}

fn job_key(job: CharacterJob) -> &'static str {
    match job {
        CharacterJob::Adventurer => "adventurer",
        CharacterJob::Warrior => "warrior",
        CharacterJob::Mage => "mage",
        CharacterJob::Scout => "scout",
        CharacterJob::Ranger => "ranger",
        CharacterJob::Merchant => "merchant",
        CharacterJob::Sentinel => "sentinel",
    }
}
