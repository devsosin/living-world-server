//! 캐릭터 한 명의 개인 상태 묶음 (D-185). 활성 캐릭터의 값은 `WorldState` 의 평평한 필드에 있고,
//! 나머지는 `Personal` 로 접혀 `Roster` 에 보관된다. 활성을 바꾸는 일은 필드 교환(`swap_with`) 한 번이다.

use std::mem::swap;

use living_world_domain::character::{Character, Codex};
use living_world_domain::item::PendingLoot;
use living_world_domain::roamer::RoamerId;
use living_world_domain::time::GameTime;
use living_world_domain::unit::{Army, FormationCell, PendingTamed, Tactic};
use living_world_protocol::{BattleId, ClassOffer, Encounter, StateVersion};
use living_world_rules::battle::RewardLedger;
use living_world_rules::capture::TameLedger;
use living_world_rules::movement::{ResumeMove, Travel};
use living_world_rules::recovery::RestState;

use crate::world::constants::INITIAL_STATE_VERSION;
use crate::world::repository::{EventLog, IdempotencyLog, NearbyBus, TravelLog};
use crate::world::types::{AutoTraining, AwayMark, DialogueSession, WorldState};

/// 월드 공유가 아닌 개인 상태 전부. 필드를 더하면 `swap_with`·`of` 가 컴파일되지 않아 빠뜨릴 수 없다.
#[derive(Debug)]
pub struct Personal {
    pub character: Character,
    pub army: Army,
    pub pending: PendingTamed,
    pub pending_loot: Vec<PendingLoot>,
    pub tactic: Tactic,
    pub formation: Vec<FormationCell>,
    pub state_version: StateVersion,
    pub events: EventLog,
    pub idempotency: IdempotencyLog,
    pub travel: Option<Travel>,
    pub encounter: Option<Encounter>,
    pub battle: Option<BattleId>,
    pub battle_seed: Option<u64>,
    pub rewards: RewardLedger,
    pub tames: TameLedger,
    pub engaging: bool,
    pub encounter_cooldown_until: Option<GameTime>,
    pub nearby: NearbyBus,
    pub travel_log: TravelLog,
    pub stamina_mark: GameTime,
    pub rest: Option<RestState>,
    pub resume: Option<ResumeMove>,
    pub vitals_mark: GameTime,
    pub approach: Option<RoamerId>,
    pub contact: Option<RoamerId>,
    pub last_trade: Option<String>,
    pub last_run: u64,
    pub codex: Codex,
    pub investigating_until: Option<GameTime>,
    pub away: Option<AwayMark>,
    pub dialogue: DialogueSession,
    pub offers: Vec<ClassOffer>,
    pub auto_training: Option<AutoTraining>,
}

impl Personal {
    /// 막 시작한 캐릭터의 빈 개인 상태 (기록·장부 없음). 저장본·시작 데이터가 그 위에 값을 써 넣는다.
    pub fn blank(character: Character, now: GameTime) -> Personal {
        Personal {
            character,
            army: Army::empty(),
            pending: PendingTamed::empty(),
            pending_loot: Vec::new(),
            tactic: Tactic::default(),
            formation: Vec::new(),
            state_version: StateVersion(INITIAL_STATE_VERSION),
            events: EventLog::new(),
            idempotency: IdempotencyLog::new(),
            travel: None,
            encounter: None,
            battle: None,
            battle_seed: None,
            rewards: RewardLedger::default(),
            tames: TameLedger::default(),
            engaging: false,
            encounter_cooldown_until: None,
            nearby: NearbyBus::new(),
            travel_log: TravelLog::default(),
            stamina_mark: now,
            rest: None,
            resume: None,
            vitals_mark: now,
            approach: None,
            contact: None,
            last_trade: None,
            last_run: 0,
            codex: Codex::default(),
            investigating_until: None,
            away: None,
            dialogue: DialogueSession::default(),
            offers: Vec::new(),
            auto_training: None,
        }
    }

    /// 상태에서 개인 부분만 가져온다 (공유 부분은 버린다). 새 캐릭터를 `initial_state` 로 만든 시작 상태에서 뜰 때 쓴다.
    pub fn of(state: WorldState) -> Personal {
        Personal {
            character: state.character,
            army: state.army,
            pending: state.pending,
            pending_loot: state.pending_loot,
            tactic: state.tactic,
            formation: state.formation,
            state_version: state.state_version,
            events: state.events,
            idempotency: state.idempotency,
            travel: state.travel,
            encounter: state.encounter,
            battle: state.battle,
            battle_seed: state.battle_seed,
            rewards: state.rewards,
            tames: state.tames,
            engaging: state.engaging,
            encounter_cooldown_until: state.encounter_cooldown_until,
            nearby: state.nearby,
            travel_log: state.travel_log,
            stamina_mark: state.stamina_mark,
            rest: state.rest,
            resume: state.resume,
            vitals_mark: state.vitals_mark,
            approach: state.approach,
            contact: state.contact,
            last_trade: state.last_trade,
            last_run: state.last_run,
            codex: state.codex,
            investigating_until: state.investigating_until,
            away: state.away,
            dialogue: state.dialogue,
            offers: state.offers,
            auto_training: state.auto_training,
        }
    }

    /// 상태의 개인 필드와 값을 맞바꾼다 (한 번 부르면 활성이 바뀌고, 다시 부르면 되돌아온다).
    pub fn swap_with(&mut self, state: &mut WorldState) {
        let Personal {
            character,
            army,
            pending,
            pending_loot,
            tactic,
            formation,
            state_version,
            events,
            idempotency,
            travel,
            encounter,
            battle,
            battle_seed,
            rewards,
            tames,
            engaging,
            encounter_cooldown_until,
            nearby,
            travel_log,
            stamina_mark,
            rest,
            resume,
            vitals_mark,
            approach,
            contact,
            last_trade,
            last_run,
            codex,
            investigating_until,
            away,
            dialogue,
            offers,
            auto_training,
        } = self;
        swap(character, &mut state.character);
        swap(army, &mut state.army);
        swap(pending, &mut state.pending);
        swap(pending_loot, &mut state.pending_loot);
        swap(tactic, &mut state.tactic);
        swap(formation, &mut state.formation);
        swap(state_version, &mut state.state_version);
        swap(events, &mut state.events);
        swap(idempotency, &mut state.idempotency);
        swap(travel, &mut state.travel);
        swap(encounter, &mut state.encounter);
        swap(battle, &mut state.battle);
        swap(battle_seed, &mut state.battle_seed);
        swap(rewards, &mut state.rewards);
        swap(tames, &mut state.tames);
        swap(engaging, &mut state.engaging);
        swap(
            encounter_cooldown_until,
            &mut state.encounter_cooldown_until,
        );
        swap(nearby, &mut state.nearby);
        swap(travel_log, &mut state.travel_log);
        swap(stamina_mark, &mut state.stamina_mark);
        swap(rest, &mut state.rest);
        swap(resume, &mut state.resume);
        swap(vitals_mark, &mut state.vitals_mark);
        swap(approach, &mut state.approach);
        swap(contact, &mut state.contact);
        swap(last_trade, &mut state.last_trade);
        swap(last_run, &mut state.last_run);
        swap(codex, &mut state.codex);
        swap(investigating_until, &mut state.investigating_until);
        swap(away, &mut state.away);
        swap(dialogue, &mut state.dialogue);
        swap(offers, &mut state.offers);
        swap(auto_training, &mut state.auto_training);
    }
}
