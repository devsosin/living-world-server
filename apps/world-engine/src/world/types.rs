//! 월드 한 개의 메모리 상태. 월드 액터(`WorldStore`)만 가진다.

use std::collections::BTreeMap;
use std::sync::Arc;

use living_world_ai_client::AiTelemetry;
use living_world_domain::character::{Character, Codex, TrainingSource};
use living_world_domain::ids::{LocationId, NpcId};
use living_world_domain::item::PendingLoot;
use living_world_domain::map::GameMap;
use living_world_domain::party::PartyBook;
use living_world_domain::roamer::{EncounterLocks, Roamer, RoamerId};
use living_world_domain::stats::StatId;
use living_world_domain::time::GameTime;
use living_world_domain::unit::{Army, FormationCell, PendingTamed, Tactic};
use living_world_protocol::{
    BattleId, ClassOffer, Encounter, EventBody, EventSeq, LineSource, StateVersion,
};
use living_world_rules::battle::RewardLedger;
use living_world_rules::capture::TameLedger;
use living_world_rules::movement::{ResumeMove, Travel};
use living_world_rules::random::SeededRandom;
use living_world_rules::recovery::RestState;
use tokio::sync::Notify;

use super::constants::INITIAL_STATE_VERSION;
use super::faction::Politics;
use super::persist::StartingKit;
use super::repository::{
    Catalog, ChatBook, ChatBus, ClientSignal, EventCopies, EventLog, IdempotencyLog, NearbyBus,
    ProposalLedger, TravelLog,
};
use super::roster::{Roster, world_state};
use super::scheduler::JobQueue;
use super::usecase::{
    observe_codex, observe_quests, quest_trigger, reconcile_offers, reevaluates_offers,
};

/// 자동 수련 세션: 서버가 허수아비를 대신 치는 동안의 진행.
#[derive(Debug, Clone)]
pub struct AutoTraining {
    /// 지금 치는 출처 (무기가 정한다).
    pub source: TrainingSource,
    /// 세션을 켠 때의 시간 배율 (타격 간격).
    pub time_scale: f64,
    /// 시작한 뒤 친 횟수.
    pub hits: u32,
    /// 시작한 뒤 +1 이 난 스탯.
    pub gained: Vec<StatId>,
    /// 마지막 요약에 실은 `gained` 길이 (늘었을 때만 진행 요약을 낸다).
    pub reported_gained: usize,
}

world_state! {
    /// 확정 상태와 그 기록. 바꾸는 길은 액터에 보낸 명령 하나뿐이다.
    ///
    /// 개인 필드(캐릭터마다 하나)와 월드 공유 필드를 한 곳에서 적는다. 개인 필드 목록에서 `Personal`(접힌 캐릭터)·
    /// `PersonalRef`(저장용 빌린 모습)·필드 교환이 만들어지므로 필드를 더할 곳은 여기 한 곳이다.
    /// 개인 필드는 지금 활성인 캐릭터의 값이다 (`activate` 가 바꾼다).
    pub struct WorldState {
        shared {
            /// 월드에 있는 캐릭터들과 소유 장부 (D-185). 아래 개인 필드는 지금 활성인 캐릭터의 값이다 (`activate` 가 바꾼다).
            pub roster: Roster,
            /// 월드의 파티와 초대 (실시간 기준, D-186). 캐릭터 사이의 관계라 개인 상태가 아니다.
            pub parties: PartyBook,
            pub map: GameMap,
            /// 마지막으로 발급한 행동 작업 번호.
            pub last_job: u64,
            /// 완료 예정 작업 (이동 도착).
            pub jobs: JobQueue,
            /// 조우 판정·종 선택용 난수원 (서버 하나, 시드 고정).
            pub rng: SeededRandom,
            pub catalog: Catalog,
            /// 세력·영토·사건 (SRV-39). 바꾸는 길은 세력 틱·사건 기여·종결 usecase 뿐이다.
            pub politics: Politics,
            /// 마지막으로 발급한 조우 상대 개체 번호.
            pub last_entity: u64,
            /// 마지막으로 발급한 전투 번호.
            pub last_battle: u64,
            /// 패배 후송지 (시작 거점).
            pub home: LocationId,
            /// 조우를 전투로 잇는 출발점: 있으면 조우가 생길 때 알리고 `engaging` 을 켠다 (없으면 조우만 남는다).
            pub engage: Option<Arc<Notify>>,
            /// 배회 개체 (D-010): 정의와 생존 상태(`respawn_at`)만 든다. 위치는 `world_seed` 와 게임 시각에서 계산한다.
            pub roamers: Vec<Roamer>,
            /// 개체 위치·지각 계산용 월드 시드 (같은 시드·같은 시각이면 같은 주변).
            pub world_seed: u64,
            /// 활동 처리(`activity`)가 쓰는 지금의 게임 시각: 시계를 받지 못하는 전투 정산 길이 전투 종료 때 채운다 (저장하지 않는다).
            pub activity_time: GameTime,
            /// 재시작 따라잡기 중인가. 켜져 있으면 수련(스탯 +1)을 올리지 않는다: 접속 없이 쌓이는 카운터는 없다 (저장하지 않는다).
            pub catching_up: bool,
            /// 운영자가 월드를 일시정지했는가 (SRV-78). 새 행동·채팅은 `WORLD_PAUSED` 로 거절한다. 저장소 `world_control` 이 정본이라 저장본 문서에는 담지 않는다.
            pub paused: bool,
            /// 조우 잠금 (D-190): 전투가 쥔 개체. 저장하지 않는다.
            pub locks: EncounterLocks,
            /// AI 계측·상태 손잡이 (스냅샷 `ai`). 저장하지 않는다. 시작 조립이 설정대로 바꿔 끼운다.
            pub ai: AiTelemetry,
            /// 평가한 AI 제안 장부 (중복 거부, 서버 전용 `proposal_decided` 기록). 저장하지 않는다.
            pub proposals: ProposalLedger,
            /// 클라이언트 신호 (접속 판정, design/34 D-144). 저장하지 않는다.
            pub signal: ClientSignal,
            /// 월드 사건의 사본 장부 (AI 연출을 모든 사본에 입히는 데 쓴다). 저장하지 않는다.
            pub event_copies: EventCopies,
            /// 신규 캐릭터의 시작 상태 원본 (가입이 복제한다, 저장하지 않는다: 월드를 만들 때마다 정적 월드에서 다시 뜬다).
            pub starting: StartingKit,
            /// 채팅 장부 (채널별 최근 글·속도 제한·차단·음소거). 저장하지 않는다: 차단·음소거는 저장소가 정본이라 시작 때 읽어 온다.
            pub chat: ChatBook,
        }
        personal blank(character: Character, now: GameTime) {
            pub character: Character = character,
            pub army: Army = Army::empty(),
            pub pending: PendingTamed = PendingTamed::empty(),
            /// 가방이 가득 차 보류된 전리품 (최대 5묶음, `claim_loot` 로 가져온다).
            pub pending_loot: Vec<PendingLoot> = Vec::new(),
            pub tactic: Tactic = Tactic::default(),
            /// 전술 진형 (design/28): 유닛별 칸. 비어 있으면 자동 배치. 편성에서 빠진 유닛의 항목이 남아 있을 수 있다.
            pub formation: Vec<FormationCell> = Vec::new(),
            pub state_version: StateVersion = StateVersion(INITIAL_STATE_VERSION),
            pub events: EventLog = EventLog::new(),
            pub idempotency: IdempotencyLog = IdempotencyLog::new(),
            /// 진행 중인 이동 (경로·출발 시각). 이동 중일 때만 있고, 도착·취소·조우로 멈추면 비운다.
            /// 노선 이동도 지점 이동도 같은 `Travel` 이라 판정·취소·진행률이 한 코드다.
            pub travel: Option<Travel> = None,
            /// 도착에서 맞닥뜨린 상대. 다음 이동을 시작하면 사라진다 (전투 연결은 server#13).
            pub encounter: Option<Encounter> = None,
            /// 진행 중인 전투 (한 월드에 하나). 있는 동안 월드 시계는 멈추고 월드 행동은 거절한다.
            pub battle: Option<BattleId> = None,
            /// 진행 중인 전투의 시드. 전투 시작 때 정해 저장하고, 재시작 뒤 같은 전투를 재현하는 데 쓴다 (전투가 끝나면 비운다).
            pub battle_seed: Option<u64> = None,
            /// 승리 보상을 이미 준 전투 (전투 ID 당 한 번).
            pub rewards: RewardLedger = RewardLedger::default(),
            /// 이미 지급한 포획 개체.
            pub tames: TameLedger = TameLedger::default(),
            /// 조우에서 전투 시작까지의 사이. 켜져 있는 동안 월드 행동을 거절한다.
            pub engaging: bool = false,
            /// 전투 뒤 조우 쿨다운이 풀리는 게임 시각 (D-006). 그 전까지 이동 중 조우 판정을 건너뛴다.
            pub encounter_cooldown_until: Option<GameTime> = None,
            /// 주변 갱신 발행 장부 (비버전 메시지).
            pub nearby: NearbyBus = NearbyBus::new(),
            /// 이 캐릭터의 WebSocket 으로 가는 채팅 메시지 (비버전, 재전송 없음).
            pub chat_feed: ChatBus = ChatBus::new(),
            /// 이동 서술 기록 (빈도 제한·이미 말한 것).
            pub travel_log: TravelLog = TravelLog::default(),
            /// `character.stamina` 를 마지막으로 확정한 게임 시각 (멈춰 있는 동안의 회복은 여기서부터 센다).
            pub stamina_mark: GameTime = now,
            /// 진행 중인 휴식 (SRV-61). 이동·전투로 끊기거나 가득 차면 비운다.
            pub rest: Option<RestState> = None,
            /// 이어 갈 수 있는 이동 (SRV-62): 이동을 시작할 때 기록하고, 도착·취소·새 이동으로 지운다.
            /// 조우로 끊긴 이동은 남아 전투 뒤 이어 가거나(`continue_after_battle`) 멈춰 선택을 기다린다.
            pub resume: Option<ResumeMove> = None,
            /// `character.hp`·`mp` 를 마지막으로 확정한 게임 시각 (자연 회복·휴식은 여기서부터 센다).
            pub vitals_mark: GameTime = now,
            /// 접근(`approach_nearby`) 중인 개체. 이동이 끝나거나 취소·조우로 멈추면 비운다.
            pub approach: Option<RoamerId> = None,
            /// 지금 조우가 개체에서 온 것이면 그 개체 (전투가 끝나면 비운다).
            pub contact: Option<RoamerId> = None,
            /// 마지막 거래의 종류·아이템 (같은 거래를 되풀이해도 `trade_sense` 누적에 세지 않는다, design/23).
            pub last_trade: Option<String> = None,
            /// 마지막으로 시작한 던전 런 번호 (런 ID 는 방 구성·함정 난수를 재현하는 시드의 일부, SRV-97).
            pub last_run: u64 = 0,
            /// 도감 발견 기록 (design/27, SRV-129). 저장본에 함께 저장된다.
            pub codex: Codex = Codex::default(),
            /// 흔적 조사에 매인 시각 (조사 20분, 저장하지 않는다). 그 전까지 이동·휴식·조사를 거절한다.
            pub investigating_until: Option<GameTime> = None,
            /// 접속이 모두 끊긴 때의 표식 (재접속 요약용, 저장하지 않는다).
            pub away: Option<AwayMark> = None,
            /// 열려 있는 NPC 대화와 직전 선택 (규칙 기반 대화, 저장하지 않는다. 다시 접속하면 NPC 에게 다시 말을 건다).
            pub dialogue: DialogueSession = DialogueSession::default(),
            /// 알린 직업 제안 (design/21): 시간 제한이 없고 요건을 잃을 때만 빠진다. 저장본에 함께 저장된다.
            pub offers: Vec<ClassOffer> = Vec::new(),
            /// 켜진 자동 수련 세션 (design/34 C). 저장하지 않는다.
            pub auto_training: Option<AutoTraining> = None,
        }
    }
}

impl WorldState {
    /// 확정한 이벤트를 로그에 남기고, 그 이벤트가 알리는 도감 발견을 기록한다.
    pub fn append_event(&mut self, text: String, body: EventBody) {
        observe_codex(self, &body);
        let reevaluate = reevaluates_offers(&body);
        let trigger = quest_trigger(&body);
        self.events.append(self.state_version, text, body);
        observe_quests(self, trigger);
        if reevaluate {
            reconcile_offers(self);
        }
    }
}

/// 자리를 비우기 시작한 때의 표식: 돌아왔을 때 그 뒤 일을 요약하는 기준 (저장하지 않는다).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AwayMark {
    /// 이 순번 뒤의 이벤트가 요약 대상이다.
    pub seq: EventSeq,
    pub time: GameTime,
    pub level: u32,
    pub exp: u64,
}

/// NPC 대화 세션 (한 번에 하나, 저장하지 않는다). 대화는 읽기 전용이라 월드 상태 버전을 올리지 않는다.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DialogueSession {
    /// AI 가 보낸 NPC 별 의뢰 힌트 (SRV-178, 저장하지 않는다. 제안이 열릴 때 조건을 다시 본다).
    pub hints: BTreeMap<NpcId, QuestHint>,
    /// 지금 열려 있는 대화.
    pub active: Option<ActiveDialogue>,
    /// 가장 최근 선택 (같은 선택의 되풀이를 한 번만 처리하는 멱등 기준).
    pub last_choice: Option<LastChoice>,
    /// 가장 최근에 닫힌 대화 ID (`dialogue_end` 를 되풀이해도 같은 응답을 주기 위해).
    pub last_closed: Option<String>,
}

/// AI 가 고른 의뢰 템플릿과 문구 (힌트일 뿐, 목표·보상은 서버 표).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestHint {
    pub template: String,
    pub text: String,
}

/// 지금 열려 있는 의뢰 제안 (제안 줄 노드에 있을 때).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenOffer {
    pub template: String,
    pub text: String,
    pub source: LineSource,
}

/// 열려 있는 대화: 어느 NPC 와 어느 노드에 있는가.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveDialogue {
    pub id: String,
    pub npc: NpcId,
    pub node: String,
    /// 지금 노드 대사를 기록한 `dialogue_line` 이벤트 순번 (AI 대사가 늦게 도착하면 그 줄에 입힌다).
    pub line_seq: Option<EventSeq>,
    /// 제안 줄 노드(`quest_offer`)에 있을 때의 의뢰 제안.
    pub offer: Option<OpenOffer>,
}

/// 마지막으로 처리한 선택.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastChoice {
    pub dialogue_id: String,
    pub from_node: String,
    pub choice_id: String,
}
