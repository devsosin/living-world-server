//! 스냅샷 본문.

use living_world_domain::map::GameMap;
use living_world_domain::unit::{PendingTamed, Tactic};
use serde::{Deserialize, Serialize};

use super::catalog::Catalog;
use super::character::CharacterView;
use super::clock::WorldClock;
use super::encounter::Encounter;
use super::movement::Movement;
use super::nearby::NearbyView;
use super::players::PlayerView;
use super::scene::SceneView;
use crate::action::ActionId;
use crate::ai::AiView;
use crate::dialogue::{ClassOffer, NpcHere, OpenDialogue};
use crate::discovery::{ExplorationView, SpecialAction};
use crate::explore::{DungeonEntrance, DungeonView, PlacesView};
use crate::formation::FormationView;
use crate::item::PendingLoot;
use crate::party::{PartyInviteView, PartyView};
use crate::pause::PausedMove;
use crate::quest::QuestView;
use crate::rest::RestView;
use crate::squad::ArmyView;
use crate::trade::{ShopView, TavernView};
use crate::version::{EventSeq, StateVersion};
use crate::world::WorldView;

/// 이 플레이어가 보는 확정 상태 전체.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Snapshot {
    /// 이 스냅샷에 반영된 마지막 이벤트 순번. 이후 `seq` 부터 이어 받는다.
    pub seq: EventSeq,
    pub state_version: StateVersion,
    pub clock: WorldClock,
    pub map: GameMap,
    pub character: CharacterView,
    pub army: ArmyView,
    /// 슬롯이 없어 편입을 기다리는 포획 개체. 없으면 빈 목록.
    #[serde(default)]
    pub pending_tamed: PendingTamed,
    pub tactic: Tactic,
    /// 이동 중이 아니면 `null` (경로 위에서 멈춰 있어도 `null` — `character.position` 의
    /// `stopped_on_route` 로 알 수 있다).
    pub movement: Option<Movement>,
    /// 조우 중이 아니면 `null`.
    pub encounter: Option<Encounter>,
    /// 지금 요청할 수 있는 행동.
    pub available_actions: Vec<ActionId>,
    /// PHASE 1 세계 소식. 없으면 생략(PHASE 0 서버).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub world: Option<WorldView>,
    /// PHASE 1 주변 상황. 없으면 생략(주변 모델이 없는 서버).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nearby: Option<NearbyView>,
    /// 쉬는 중이면 휴식 상태 (HP·MP 가 늘어나는 중, 예상 완료 시각). 아니면 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rest: Option<RestView>,
    /// 전투 뒤 멈춰 선택을 기다리는 이동. 없으면 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused_move: Option<PausedMove>,
    /// PHASE 2 정의 묶음(아이템·발견한 스킬). 없으면 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog: Option<Catalog>,
    /// 정의 번들 버전 (design/30 4절, `GET /catalog/index.json` 의 `catalog_version`). 클라이언트가 가진 번들과 다르면 인덱스를 다시 받는다. 없으면 생략(옛 서버).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_version: Option<String>,
    /// 지금 선 곳의 장면 배경 자산 이름 (design/30 1절). 장면 표에 맞는 행이 없으면 생략 — 클라이언트가 지금처럼 종류·지형으로 고른다.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<SceneView>,
    /// 가방이 가득 차 보류된 전리품 (최대 5). 없으면 빈 목록.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending_loot: Vec<PendingLoot>,
    /// 발견한 숨은 장소와 진행 중인 흔적 체인.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub places: Option<PlacesView>,
    /// 던전 중이면 런 상태. 아니면 생략(`null`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dungeon: Option<DungeonView>,
    /// 지금 위치가 던전 입구일 때만.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dungeon_entrances: Vec<DungeonEntrance>,
    /// 상점이 있는 정착지에 정지해 있을 때만.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shop: Option<ShopView>,
    /// 주점이 있는 정착지에 정지해 있을 때만.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tavern: Option<TavernView>,
    /// 도감 발견 기록의 개정 번호. 바뀌면 `GET /api/codex` 를 다시 읽는다 (SRV-129). 없으면 생략(옛 서버).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codex_rev: Option<u64>,
    /// 전술 진형 격자와 저장된 칸 (design/28). 없으면 생략(옛 서버·진형 기능이 없는 서버).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub formation: Option<FormationView>,
    /// 서버가 표시한 특수 행동 (design/29 3.1). 없으면 생략(행동 패널 숨김). 항목의 `action_id` 는 항상 `available_actions` 에 있다.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub special_actions: Vec<SpecialAction>,
    /// 자동 발견 힌트 (design/29 6.8). 유효한 힌트가 없으면 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exploration: Option<ExplorationView>,
    /// 지금 장소의 NPC (ID 순). 없으면 생략(NPC 가 없거나 옛 서버).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub npcs_here: Vec<NpcHere>,
    /// 받을 수 있는 직업 제안 (만료 없음). 없으면 생략.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub class_offers: Vec<ClassOffer>,
    /// 열려 있는 NPC 대화 (마지막 줄과 선택지). 없으면 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dialogue: Option<OpenDialogue>,
    /// 진행 중인 의뢰 (SRV-178). 없으면 생략.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub quests: Vec<QuestView>,
    /// AI 상태 (PHASE 3). 없으면 생략 = "AI 없음"(옛 서버).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ai: Option<AiView>,
    /// 내가 속한 파티 (파티원만 정확한 값). 파티가 없으면 생략.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub party: Option<PartyView>,
    /// 내가 받은 유효한 초대. 없으면 생략.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub party_invites: Vec<PartyInviteView>,
    /// 이 수신자에게 보이는 다른 플레이어 (D-191): 파티원은 정확히, 비파티는 지각 반경 안만 굵게. 수신자별로 서버가 거른다
    /// (`visible_players`). 없으면 생략 = 다른 플레이어가 없거나 옛 서버.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub players: Vec<PlayerView>,
}
