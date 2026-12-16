//! 세력·영토·사건의 가변 상태. 월드 액터(`WorldState`)만 가진다.

use living_world_domain::event::WorldEvent;
use living_world_domain::faction::{Diplomacy, DiplomacyEntry, Faction};
use living_world_domain::ids::{EventId, FactionId, RegionId};
use living_world_domain::territory::Territory;
use living_world_domain::time::GameTime;
use living_world_rules::chief::ChiefAction;
use living_world_rules::random::SeededRandom;

use super::constants::POLITICS_SEED_MIX;
use crate::world::war::ActiveWar;

/// 세력·영토·사건과 세력용 난수. 바꾸는 길은 틱·기여·종결 usecase 뿐이다.
#[derive(Debug)]
pub struct Politics {
    pub factions: Vec<Faction>,
    pub territories: Vec<Territory>,
    /// 진행 중인 사건과 최근 끝난 사건 (생성 순).
    pub events: Vec<WorldEvent>,
    /// 마지막으로 발급한 사건 번호.
    pub last_event: u64,
    pub rng: SeededRandom,
    /// 진행 중인 국경전 (SRV-41). 사건이 끝나면 거둔다.
    pub wars: Vec<ActiveWar>,
    /// AI Chief 를 켠 세력 (`ai_chief` 플래그, D-107: 기본 꺼짐). 켠 세력만 AI 제안을 먼저 쓰고, 없거나 거부되면 같은 틱에 정책이 정한다.
    pub ai_chief: Vec<FactionId>,
    /// 검증을 통과해 다음 틱을 기다리는 AI 계획 (세력당 하나, 새 계획이 옛 것을 대신한다). 저장하지 않는다: 재시작하면 정책.
    pub chief_plans: Vec<(FactionId, ChiefAction)>,
    /// World AI 가 연 사건의 시작 시각 (콘텐츠 예산, SRV-69). 저장한다: 재시작이 예산을 되돌리지 않게.
    pub ai_events: Vec<GameTime>,
}

impl Politics {
    /// 정적 월드의 시작 상태. 사건은 없다.
    pub fn new(factions: Vec<Faction>, territories: Vec<Territory>, seed: u64) -> Politics {
        Politics {
            factions,
            territories,
            events: Vec::new(),
            last_event: 0,
            rng: SeededRandom::new(seed ^ POLITICS_SEED_MIX),
            wars: Vec::new(),
            ai_chief: Vec::new(),
            chief_plans: Vec::new(),
            ai_events: Vec::new(),
        }
    }

    /// 세력 난수를 월드 시드로 다시 맞춘다.
    pub fn reseed(&mut self, seed: u64) {
        self.rng = SeededRandom::new(seed ^ POLITICS_SEED_MIX);
    }

    /// 다음 사건 ID.
    pub fn next_event_id(&mut self) -> EventId {
        self.last_event += 1;
        EventId::new(format!("evt_{}", self.last_event))
    }

    pub fn faction(&self, id: &FactionId) -> Option<&Faction> {
        self.factions.iter().find(|faction| &faction.id == id)
    }

    pub fn faction_mut(&mut self, id: &FactionId) -> Option<&mut Faction> {
        self.factions.iter_mut().find(|faction| &faction.id == id)
    }

    /// 이 세력은 AI Chief 가 켜져 있는가.
    pub fn is_ai_chief(&self, id: &FactionId) -> bool {
        self.ai_chief.contains(id)
    }

    /// AI 계획을 맡긴다 (같은 세력의 옛 계획은 대신한다).
    pub fn set_plan(&mut self, id: FactionId, action: ChiefAction) {
        self.chief_plans.retain(|(faction, _)| faction != &id);
        self.chief_plans.push((id, action));
    }

    /// 맡겨 둔 AI 계획을 꺼낸다 (한 번만 쓴다).
    pub fn take_plan(&mut self, id: &FactionId) -> Option<ChiefAction> {
        let at = self
            .chief_plans
            .iter()
            .position(|(faction, _)| faction == id)?;
        Some(self.chief_plans.remove(at).1)
    }

    pub fn territory(&self, region: &RegionId) -> Option<&Territory> {
        self.territories.iter().find(|t| &t.region == region)
    }

    pub fn territory_mut(&mut self, region: &RegionId) -> Option<&mut Territory> {
        self.territories.iter_mut().find(|t| &t.region == region)
    }

    pub fn event_mut(&mut self, id: &EventId) -> Option<&mut WorldEvent> {
        self.events.iter_mut().find(|event| &event.id == id)
    }

    pub fn event(&self, id: &EventId) -> Option<&WorldEvent> {
        self.events.iter().find(|event| &event.id == id)
    }

    /// 두 세력의 외교 상태를 양쪽에 같게 적는다 (기록이 없으면 새로 만든다).
    pub fn set_diplomacy(&mut self, a: &FactionId, b: &FactionId, state: Diplomacy) {
        for (from, with) in [(a, b), (b, a)] {
            let Some(faction) = self.faction_mut(from) else {
                continue;
            };
            match faction
                .diplomacy
                .iter_mut()
                .find(|entry| &entry.with == with)
            {
                Some(entry) => entry.state = state,
                None => faction.diplomacy.push(DiplomacyEntry {
                    with: with.clone(),
                    state,
                }),
            }
        }
    }
}
