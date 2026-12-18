//! 이벤트 본문: `kind` 와 `payload` 가 한 열거형으로 묶인다.

use living_world_domain::EntityId;
use living_world_domain::attributes::{AttributeChange, Attributes};
use living_world_domain::character::Stamina;
use living_world_domain::ids::{FactionId, ItemId, LocationId, NpcId, RegionId, RouteId, SkillId};
use living_world_domain::item::ItemStack;
use living_world_domain::map::{Bearing, MapPoint};
use living_world_domain::npc::AffinityBand;
use living_world_domain::stats::StatId;
use living_world_domain::time::{GameTime, Position};
use living_world_domain::unit::{Tactic, Unit};
use serde::{Deserialize, Serialize};

use super::catch_up::CatchUp;
use super::narration::{EncounterSource, Narration};
use crate::ai::EventStaging;
use crate::battle::{BattleEndInfo, BattleStartInfo};
use crate::dialogue::{
    ClassOfferSource, DialogueChoiceView, DialogueOutcome, DialogueText, LineSource,
};
use crate::discovery::SpecialAction;
use crate::explore::{DiscoveredPlace, DungeonSummary, RoomResult, RoomView, TrailHint};
use crate::growth::{
    AutoTrainingKind, CharacterJob, TrainingStopReason, TrainingWindowCloseReason,
};
use crate::ids::{DungeonId, RoomId, TrailId};
use crate::item::{EquipSlot, ItemRarity, ItemSource, WeaponType};
use crate::party::{InviteEnd, MoveEnd, PartyInviteView, PartyMoveView, PartyView};
use crate::path::{ModeSwitch, MoveMode, MoveModeReason, PathView};
use crate::pause::PauseReason;
use crate::rest::{RestEndReason, RestPlace};
use crate::snapshot::{Encounter, NearbyId};
use crate::squad::{BondReason, MoraleReason, UnitView};
use crate::trade::TradeKind;
use crate::version::EventSeq;
use crate::world::{
    ChiefActionKind, WarOutcome, WarSide, WarStatus, WorldEventId, WorldEventOutcome,
    WorldEventSummary,
};

/// `{"kind": "...", "payload": {...}}` 로 직렬화된다.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum EventBody {
    /// 이동 시작. 노선 이동은 `route`·`from`·`to`, 지점 이동은 서버가 계산한 `path` 를 담는다.
    MoveStarted {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        route: Option<RouteId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<LocationId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<LocationId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<PathView>,
        started_at_seconds: GameTime,
        arrives_at_seconds: GameTime,
        /// 전투 뒤 `continue_after_battle` 로 서버가 자동으로 이어 간 이동이면 `true`.
        #[serde(default, skip_serializing_if = "is_false")]
        resumed: bool,
        /// 이동 중에 새 목적지를 받아 이전 이동을 바꿔 시작한 이동이면 `true` (취소 이벤트는 없다. 출발점은 그때의 보간 지점).
        #[serde(default, skip_serializing_if = "is_false")]
        redirected: bool,
    },
    /// 도착. 장소에 닿으면 `location`, 임의 지점이면 `point`(목적지 좌표)가 온다.
    MoveCompleted {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        location: Option<LocationId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        point: Option<MapPoint>,
    },
    /// 이동을 취소해 멈췄다. 노선 위면 `position`(`stopped_on_route`), 지점 이동이면 `point`(멈춘 좌표).
    MoveCancelled {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        position: Option<Position>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        point: Option<MapPoint>,
    },
    /// 이동 중 수단이 바뀌었다 (플레이어의 `set_move_mode` 이거나 스태미나 바닥 자동 걷기). `arrives_at_seconds` 는 새 도착 시각이다.
    MoveModeChanged {
        mode: MoveMode,
        reason: MoveModeReason,
        arrives_at_seconds: GameTime,
        /// 전환 시점의 스태미나.
        stamina: Stamina,
        /// 달리기로 바꿨고 스태미나가 바닥나 걷기로 돌아갈 예정이면 그 전환.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mode_switch: Option<ModeSwitch>,
    },
    /// 전투 뒤 이동을 이어 가지 않고 그 자리에서 멈췄다 (패배·도주·무승부, 또는 HP 30% 미만). `paused_move` 와 같은 값이다.
    MovePaused {
        reason: PauseReason,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        destination: Option<LocationId>,
        target: MapPoint,
    },
    /// 휴식을 시작했다 (SRV-61). `hp`·`mp` 는 시작 시점 값이고 `full_at_seconds` 는 둘 다 가득 차는 예상 시각이다.
    RestStarted {
        place: RestPlace,
        started_at_seconds: GameTime,
        full_at_seconds: GameTime,
        hp: u32,
        mp: u32,
    },
    /// 휴식이 끝났다. `hp`·`mp` 는 끝난 시점 값이다.
    RestEnded {
        reason: RestEndReason,
        hp: u32,
        mp: u32,
    },
    /// 조우 시작. 이동 중 조우면 `position`(노선 위) 또는 `point`(지점 정지 좌표)에 멈춘 곳이 온다
    /// (도착 때 조우면 둘 다 생략).
    EncounterStarted {
        encounter: Encounter,
        /// 조우가 열린 경위. 주변 모델이 없던 서버는 생략한다.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source: Option<EncounterSource>,
        /// 개체와의 접촉(`noticed`·`approach`)일 때 그 개체 ID.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        roamer_id: Option<NearbyId>,
        /// `source: dungeon` 일 때 전투가 열린 방 ID.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dungeon_room: Option<RoomId>,
        /// 상대가 NPC(몬스터가 아닌 개체)이면 `true`. 클라이언트 특별 이벤트 카드가 쓴다.
        #[serde(default, skip_serializing_if = "is_false")]
        npc: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        position: Option<Position>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        point: Option<MapPoint>,
    },
    UnitEnlisted {
        unit: Unit,
    },
    /// 위의 종류에 속하지 않는 상태 변경.
    StateChanged {
        cause: StateChangeCause,
    },
    /// 전투 시작. 이후 프레임은 이벤트가 아니다 (`BattleMessage`).
    BattleStarted(BattleStartInfo),
    BattleEnded(BattleEndInfo),
    /// 사건 시작.
    WorldEventStarted {
        event: WorldEventSummary,
    },
    /// 사건 진행도·상태 갱신.
    WorldEventUpdated {
        event: WorldEventSummary,
    },
    /// 사건 종료.
    WorldEventResolved {
        event: WorldEventSummary,
        outcome: WorldEventOutcome,
    },
    /// 지역 통제권이 바뀌었다. `cause` 는 원인 사건 ID.
    TerritoryChanged {
        region_id: RegionId,
        from: FactionId,
        to: FactionId,
        cause: Option<WorldEventId>,
    },
    /// 세력 Chief 의 결정 소식 (정찰·공격·보급·협상). `text` 는 서버 템플릿 문장이다. 사건이 아니라 세계의 움직임을 알린다.
    ChiefAction {
        faction: FactionId,
        action: ChiefActionKind,
        /// 행동이 겨냥한 지역 (공격·정찰: 상대 세력의 영토). 없으면 생략.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        region: Option<RegionId>,
    },
    /// 국경전 단계 보고. `text` 는 서버 템플릿 문장이다.
    WarReport {
        event_id: WorldEventId,
        /// 단계 번호 (1 부터).
        phase: u32,
        /// `sides[0]` 은 언제나 공격측, `sides[1]` 은 방어측이다. 사기는 0~100 정수.
        sides: Vec<WarSide>,
        /// 전선 위치 0~1: 공격측(`sides[0]`)이 차지한 전선의 몫. 0.5 에서 시작해 1.0 이면 방어측 거점이 무너져
        /// 점령(`occupied`), 0.0 이면 공격측이 출발선까지 밀려 방어 성공(`defense_held`)이다.
        front: f64,
        status: WarStatus,
        /// `status: ended` 일 때만.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outcome: Option<WarOutcome>,
    },
    /// 이동 서술. `seq` 는 오르지만 `state_version` 은 오르지 않는다. 이벤트 조회로 복원된다.
    Narration(Narration),
    /// "자리를 비운 동안" 요약 (D-019). `seq` 는 오르지만 `state_version` 은 오르지 않는다.
    CatchUpCompleted(CatchUp),
    /// 아이템을 얻었다 (전투·던전 방·상점·보류 수령). 전리품 정산은 한 번의 상태 변경으로 원자적이다.
    ItemGained {
        item: ItemId,
        count: u32,
        source: ItemSource,
        /// 아이템 정의의 희귀도. 정의에 없으면 생략.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rarity: Option<ItemRarity>,
    },
    /// 가방이 가득 차 전리품이 `pending_loot` 로 보류됐다.
    LootPending {
        item: ItemId,
        count: u32,
    },
    /// 보류가 상한(5묶음)을 넘어 가장 오래된 전리품이 폐기됐다.
    LootDiscarded {
        item: ItemId,
        count: u32,
    },
    /// 장비가 바뀌었다 (`from`·`to` 는 아이템 ID 또는 비어 있음).
    EquipmentChanged {
        slot: EquipSlot,
        from: Option<ItemId>,
        to: Option<ItemId>,
    },
    /// 소모품을 썼다. 회복한 만큼만 값이 온다.
    ItemUsed {
        item: ItemId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hp: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        mp: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        food: Option<u32>,
    },
    /// 스킬을 발견했다 (D-035). 발견 즉시 숙련 1. 발견 조건은 어떤 이벤트에도 싣지 않는다.
    SkillDiscovered {
        skill: SkillId,
    },
    /// 적이 쓴 스킬을 목격했다 (D-068). 도감에만 더해지고 익힌 것은 아니다 (`skill_progress` 에 들어가지 않는다).
    SkillSeen {
        skill: SkillId,
        source: SkillSeenSource,
    },
    /// 본 적만 있던 스킬을 익혔다 (D-074). 숙련 1 로 `skill_progress` 에 들어가고 사용할 수 있다. 조건은 싣지 않는다.
    SkillLearned {
        skill: SkillId,
    },
    SkillMasteryUp {
        skill: SkillId,
        level: u32,
    },
    WeaponProficiencyUp {
        weapon_type: WeaponType,
        level: u32,
    },
    /// 시작 무기를 골랐다 (직업은 그대로, D-029 정정).
    StartingWeaponChosen {
        weapon: ItemId,
    },
    /// 기본 직업을 골랐다 (`adventurer` → 직업, 한 번만).
    ClassChosen {
        to: CharacterJob,
    },
    /// 전직했다. 레벨·경험치는 그대로이고 능력치만 새 곡선으로 다시 계산된다.
    ClassAdvanced {
        from: CharacterJob,
        to: CharacterJob,
    },
    /// 레벨업으로 스탯 포인트를 얻었다. `unspent_points` 는 지급 뒤 미배분 총량이다.
    StatPointsGained {
        points: u32,
        unspent_points: u32,
    },
    /// 스탯 포인트 1개를 배분했다(되돌릴 수 없다). `changes` 는 바뀐 능력치의 전후 값이다.
    StatAllocated {
        stat: StatId,
        unspent_points: u32,
        changes: Vec<AttributeChange>,
    },
    /// 부대 유닛의 스탯 포인트 1개를 배분했다 (되돌릴 수 없다, `allocate_unit_stat`). `changes` 는 바뀐 능력치의 전후 값이다.
    UnitStatAllocated {
        unit_id: EntityId,
        stat: StatId,
        /// 배분 뒤 이 유닛의 미배분 포인트.
        unspent_points: u32,
        changes: Vec<AttributeChange>,
    },
    /// 부대 유닛이 같은 라인의 다음 직업 단계로 승급했다 (`promote_unit`, 되돌릴 수 없다). `changes` 는 바뀐 능력치의 전후 값이다.
    UnitPromoted {
        unit_id: EntityId,
        from_job: String,
        to_job: String,
        /// 옛 호환용: 승급에 골드는 더 이상 들지 않아 항상 0 이다 (D-147).
        #[serde(default)]
        gold_spent: u32,
        changes: Vec<AttributeChange>,
    },
    /// 수련으로 스탯이 +1 올랐다 (design/33, 활동이 막대를 채웠다). `total` 은 올라간 뒤의 이 스탯 합계(수련 횟수·몫은 싣지 않는다, design/33 가시성 목록), `changes` 는 바뀐 능력치의 전후 값이다. 되돌릴 수 없다.
    StatTrained {
        stat: StatId,
        /// 옛 이벤트(SRV-468 이전)는 `trained`(수련 횟수)로 저장돼 있다: 다시 읽을 때만 받는다.
        #[serde(alias = "trained")]
        total: u32,
        changes: Vec<AttributeChange>,
    },
    /// 자동 수련 요약 (design/34 C, D-149): 타격마다 이벤트를 남기지 않고 시작할 때, `gained` 가 바뀔 때(스탯이 +1 올랐을 때), 멈출 때만 낸다 (D-168 B, 같은 문구 반복 없음). 타격 횟수는 싣지 않는다 (D-160: 수련 수치는 서버만 안다). `gained` 는 그동안 +1 이 난 스탯이다. `stopped` 가 있으면 세션이 끝났다(멈춘 이유).
    TrainingProgress {
        kind: AutoTrainingKind,
        gained: Vec<StatId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stopped: Option<TrainingStopReason>,
    },
    /// 수련 창이 닫혔다 (design/35, D-153 A): 레벨이 단계의 구간을 넘었다. 이미 얻은 숨은 점수는 남는다.
    TrainingWindowClosed {
        stage_id: String,
        reason: TrainingWindowCloseReason,
    },
    /// 부대 통솔의 거친 단계가 바뀌었다 (design/34 H-2, D-162): 경계에서 2 이상 넘어야 바뀌어 깜빡이지 않는다. 단계 번호만 싣고 값은 싣지 않는다. `tier`·`previous` 는 0~4.
    LeadershipTierChanged {
        tier: u8,
        previous: u8,
    },
    /// 단련(걷기·맷집)의 단계가 올랐다 (design/33). `passive` 는 `walking`·`toughness`. 무기 숙련은 `weapon_proficiency_up` 이 그대로 알린다.
    PassiveLevelUp {
        passive: String,
        level: u32,
    },
    /// 흔적 단서가 늘었다.
    TrailProgressed {
        trail_id: TrailId,
        clues: u32,
        needed: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hint: Option<TrailHint>,
    },
    PlaceDiscovered {
        place: DiscoveredPlace,
    },
    /// 자동 발견 힌트 (design/29 6.6): `step` 1 = 막연한 느낌, 2 = 방위(`bearing`). 서술일 뿐 상태 변화가 아니다.
    ExplorationHint {
        step: u8,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bearing: Option<Bearing>,
        text: String,
    },
    /// 새 특수 행동이 생겼다 (항목마다 한 번).
    SpecialActionOffered {
        action: SpecialAction,
    },
    DungeonEntered {
        dungeon_id: DungeonId,
        name: String,
    },
    DungeonRoomEntered {
        room: RoomView,
    },
    DungeonRoomResolved {
        room: RoomId,
        result: RoomResult,
    },
    /// 보스를 쓰러뜨려 던전을 정복했다. `rewards` 는 보스 확정 보상, `summary` 는 런 전체 요약 (D-070).
    DungeonCleared {
        dungeon_id: DungeonId,
        rewards: Vec<ItemStack>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        summary: Option<DungeonSummary>,
    },
    /// 던전 전투에서 쓰러져 거점으로 후송됐다 (쿨다운 없음, 받은 보상은 유지).
    DungeonFailed {
        dungeon_id: DungeonId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        summary: Option<DungeonSummary>,
    },
    DungeonLeft {
        dungeon_id: DungeonId,
    },
    /// 상점 거래. `gold_change` 는 금화 변화(구매는 음수). 일괄 판매는 `item`·`count` 가 없다.
    ShopTraded {
        kind: TradeKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item: Option<ItemId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        count: Option<u32>,
        gold_change: i64,
    },
    /// 일일 정산 결과 (D-033).
    UpkeepSettled {
        wage_paid: u32,
        food_used: u32,
        /// 체불된 용병.
        unpaid: Vec<EntityId>,
        /// 굶은 유닛.
        starving: Vec<EntityId>,
    },
    UnitMoraleChanged {
        unit_id: EntityId,
        /// 변화 후 사기 0~100.
        morale: u32,
        delta: i32,
        reason: MoraleReason,
    },
    /// 사기가 0 이 돼 이탈했다 (방생과 다른 원인).
    UnitDeserted {
        unit_id: EntityId,
        name: String,
    },
    UnitRecruited {
        unit: UnitView,
        /// 낸 계약금(금화). 옛 이벤트에는 없다.
        #[serde(default)]
        signing_fee: u32,
    },
    UnitDismissed {
        unit_id: EntityId,
    },
    /// 포획 몬스터가 전투 경험치를 받았다 (승리 정산 뒤). 상한 때문에 못 받았으면 `capped`.
    UnitXpGained {
        unit_id: EntityId,
        amount: u64,
        /// 변화 후 누적 경험치.
        xp: u64,
        level: u32,
        capped: bool,
    },
    /// 포획 몬스터가 레벨 업했다. 한 번에 여러 레벨이 오를 수 있다.
    UnitLevelUp {
        unit_id: EntityId,
        from: u32,
        to: u32,
        /// 변경 후 능력치.
        stats: Attributes,
        /// 이 레벨 업으로 해금된 스킬 ID.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        new_skills: Vec<String>,
    },
    UnitSkillUnlocked {
        unit_id: EntityId,
        skill: String,
    },
    /// 유대감 변화. `unit_morale_changed` 의 변화량은 유대감이 반영된 값이다.
    BondChanged {
        unit_id: EntityId,
        delta: i32,
        /// 변화 후 유대감 0~100.
        bond: u32,
        reason: BondReason,
    },
    /// NPC 의 한 줄과 선택지 (`talk_npc`·`dialogue_choose` 의 결과). `choices` 가 비면 대화가 끝난다.
    DialogueLine {
        dialogue_id: String,
        npc_id: NpcId,
        line: DialogueText,
        choices: Vec<DialogueChoiceView>,
        /// 이 줄이 마지막이다 (선택지가 없거나 선택해도 이어지지 않는다).
        #[serde(default, skip_serializing_if = "is_false")]
        ends: bool,
        /// 이 NPC 의 말투 구간 (호감도를 쌓는 NPC 만, 값 없이 구간 ID). AI 대사의 말투 힌트이고 사실이 아니다.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tone: Option<AffinityBand>,
    },
    /// NPC 가 플레이어를 대하는 구간이 바뀌었다 (design/35 D-155 B): 호감도 값은 없고 새 구간 ID 만 있다. 인사 대사의 말투가 이 구간을 따른다.
    NpcBondChanged {
        npc_id: NpcId,
        band: AffinityBand,
    },
    /// 대화가 닫혔다.
    DialogueEnded {
        dialogue_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        outcome: Option<DialogueOutcome>,
    },
    /// 직업 제안이 새로 생겼다. `text` 는 자각·시스템 알림 문구, 선택은 `choose_class`·`advance_class`.
    ClassOfferAvailable {
        offer_id: String,
        class_id: CharacterJob,
        source: ClassOfferSource,
        text: String,
        source_kind: LineSource,
    },
    /// 제안이 사라졌다 (다른 직업으로 바뀌어 요건이 더는 맞지 않는다).
    ClassOfferWithdrawn {
        offer_id: String,
    },
    /// NPC 이벤트를 마쳤다 (대화 선택지 `complete_event`). 이벤트 직업 요건이 이 완료를 읽고, 제안은 `class_offer_available` 로 따로 온다.
    NpcEventCompleted {
        event_id: String,
        npc_id: NpcId,
    },
    /// 이미 방송된 이벤트(`event_seq`)에 AI 연출 서술이 늦게 입혀졌다 (D-119, #338). 새 `seq` 를 받지만 `state_version` 은 올리지 않는다.
    /// 클라이언트는 `event_seq` 의 이벤트를 찾아 `staging` 을 바꾼다 (`dialogue_line` 이면 `line` 도 같은 문장·`source: ai` 로 바꾼다).
    StagingUpdated {
        event_seq: EventSeq,
        staging: EventStaging,
    },
    /// 의뢰를 맡았다 (대화 선택지 `quest_accept`). 목표·제목은 서버 템플릿이다.
    QuestAccepted {
        quest_id: String,
        title: String,
        npc_id: NpcId,
        goal: u32,
    },
    /// 의뢰 진행이 올랐다 (전투 승리·도착·던전 정복).
    QuestProgressed {
        quest_id: String,
        progress: u32,
        goal: u32,
    },
    /// 의뢰를 끝냈다. 보상은 서버 표의 골드·아이템이고 이 이벤트와 함께 캐릭터 골드에 들어간다.
    QuestCompleted {
        quest_id: String,
        title: String,
        reward_gold: u32,
        /// 보상 아이템 (서버 표, 가방에 못 넣은 것은 보류 전리품으로 간다). 숨은 점수 같은 숨은 보상은 싣지 않는다.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        reward_items: Vec<ItemStack>,
    },
    /// 내 파티가 바뀌었다 (멤버·역할·오프라인). `party` 가 `null` 이면 이제 파티가 없다 (떠났거나 내보내졌거나 해산). 전체 모습이라 클라이언트는 통째로 바꾼다.
    PartyUpdated {
        party: Option<PartyView>,
    },
    /// 파티 초대를 받았다. 실시간 60초 뒤 만료한다.
    PartyInviteReceived {
        invite: PartyInviteView,
    },
    /// 받은 초대가 더는 유효하지 않다 (만료·거절·파티 해산).
    PartyInviteEnded {
        invite_id: u64,
        reason: InviteEnd,
    },
    /// 파티장이 공동 이동을 제안했다 (D-187). 준비 확인은 실시간 30초: 마감까지 `party_ready` 로 답한다.
    PartyMoveProposed {
        #[serde(rename = "move")]
        travel: PartyMoveView,
    },
    /// 멤버가 준비 여부를 답했다 (같은 사람이 마감 전에 바꿀 수 있다).
    PartyMoveReady {
        move_id: String,
        member: EntityId,
        ready: bool,
    },
    /// 준비한 멤버가 출발했다. `stayed` 는 파티에 남은 채 제자리에 머무는 멤버. 출발한 멤버에게는 이어서 `move_started` 가 온다.
    PartyMoveDeparted {
        #[serde(rename = "move")]
        travel: PartyMoveView,
        stayed: Vec<EntityId>,
    },
    /// 공동 이동이 내 몫으로 끝났다: 취소됐거나, 따로 가기로 빠졌거나, 파티 조우로 멈췄다.
    PartyMoveEnded {
        move_id: String,
        reason: MoveEnd,
    },
}

/// `skill_seen` 이 스킬을 본 경로.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillSeenSource {
    /// 적이 플레이어(또는 부대)에게 쓴 스킬.
    Enemy,
}

/// `StateChanged` 의 원인.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StateChangeCause {
    /// 가방의 아이템을 버렸다 (`discard_item`). 가방 변화는 스냅샷이 말한다.
    ItemDiscarded {
        item: ItemId,
        count: u32,
    },
    Rested {
        hp: u32,
        mp: u32,
    },
    UnitReleased {
        unit_id: EntityId,
    },
    /// 전투에서 포획했지만 부대가 가득 차 편입하지 못하고 보류됐다 (방생·교체 선택 대기).
    TamedPending {
        unit_id: EntityId,
    },
    /// 보류 목록이 상한(3)을 넘어 가장 오래된 개체가 자동 방생됐다. 수동 방생(`UnitReleased`)과 별개다.
    PendingAutoReleased {
        unit_id: EntityId,
    },
    TacticSet {
        tactic: Tactic,
    },
    /// 진형을 저장했다(`set_formation`). `cells` 는 저장된 칸 수이고 0 이면 해제다.
    FormationSet {
        cells: u32,
    },
    /// 부대 유닛의 스킬 사용 순서를 저장했다(`set_unit_skill_order`). `skills` 는 저장 뒤의 순서이고, 기본으로 되돌렸으면 기본 순서다.
    UnitSkillOrderSet {
        unit_id: EntityId,
        skills: Vec<String>,
    },
}

fn is_false(value: &bool) -> bool {
    !value
}
