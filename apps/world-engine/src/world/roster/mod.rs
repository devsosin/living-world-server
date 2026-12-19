//! 활성 캐릭터 명부 (D-185 A): 월드 하나에 여러 캐릭터가 접속해 있다. 사용 사례 코드는 늘 "지금 활성인 캐릭터" 한 명의
//! 상태(`WorldState` 의 평평한 필드)만 본다. 요청이 어느 캐릭터의 것인지는 액터 입구가 정해(`WorldStore::run_as`)
//! 그 캐릭터를 활성으로 올린 뒤 작업을 돌리므로, 한 작업이 두 캐릭터를 함께 만질 길이 없다.

mod access;
mod link;
mod personal;
mod seat;
mod session;
mod signup;

use std::collections::BTreeMap;
use std::iter::once;

use living_world_domain::ids::AccountId;
use living_world_protocol::EventSeq;

use self::link::Link;
use super::repository::EventLog;
use super::types::WorldState;

pub use super::types::{Personal, PersonalRef};
pub use access::{AccessError, Caller};
pub use link::{Attach, Lease};
pub(crate) use personal::world_state;
pub use seat::Seat;
pub use session::{CHARACTER_HEADER, LegacySessions, Player, SessionResolver, parse_character};
pub use signup::{DEFAULT_MAX_PLAYERS, SignupError, SignupPolicy};

/// 월드에 있는 캐릭터와 소유 장부. 활성 캐릭터는 `WorldState` 필드에 있고 나머지는 `parked` 에 접혀 있다.
#[derive(Debug)]
pub struct Roster {
    /// 작업 사이에 늘 활성으로 돌아오는 캐릭터. 저장하는 이벤트 흐름·시계 따라잡기·세력 틱이 이 캐릭터를 따른다.
    primary: u64,
    active: u64,
    parked: BTreeMap<u64, Personal>,
    /// 모든 캐릭터(활성 포함)의 소유 계정. `None` 은 계정 도입 전부터 있던 소유 없는 캐릭터다 (D-184).
    owners: BTreeMap<u64, Option<AccountId>>,
    /// 지금 조우·전투를 진행 중인 캐릭터. 월드당 전투는 하나라(#516 전까지) 전투 런타임이 이 캐릭터로 상태를 만진다.
    battle_owner: Option<u64>,
    /// 캐릭터마다 열린 연결 수. 첫 연결이 열릴 때·마지막 연결이 닫힐 때만 접속 상태가 바뀐다 (연결 교체 중 순서가 뒤집혀도 오프라인으로 잘못 보이지 않는다).
    connections: BTreeMap<u64, Link>,
    /// 가입 정원·스위치 (D-184).
    signup: SignupPolicy,
}

impl Roster {
    /// 캐릭터 한 명(소유 없음)으로 시작하는 명부.
    pub fn new(primary: u64) -> Roster {
        Roster {
            primary,
            active: primary,
            parked: BTreeMap::new(),
            owners: BTreeMap::from([(primary, None)]),
            battle_owner: None,
            connections: BTreeMap::new(),
            signup: SignupPolicy::default(),
        }
    }

    pub fn primary(&self) -> u64 {
        self.primary
    }

    pub fn active(&self) -> u64 {
        self.active
    }

    /// 명부의 모든 캐릭터 번호 (번호 순).
    pub fn ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.owners.keys().copied()
    }

    pub fn contains(&self, id: u64) -> bool {
        self.owners.contains_key(&id)
    }

    /// 캐릭터의 소유 계정 (없는 캐릭터거나 소유 없음이면 `None`).
    pub fn owner_of(&self, id: u64) -> Option<&AccountId> {
        self.owners.get(&id)?.as_ref()
    }

    /// 계정이 소유한 캐릭터 번호 (번호 순).
    pub fn owned_by<'a>(&'a self, account: &'a AccountId) -> impl Iterator<Item = u64> + 'a {
        self.owners
            .iter()
            .filter(move |(_, owner)| owner.as_ref() == Some(account))
            .map(|(&id, _)| id)
    }

    /// 소유 장부를 맞춘다 (저장소의 `CharacterRegistry` 가 정한 값을 메모리에 반영한다). 명부에 없는 캐릭터는 무시한다.
    pub fn set_owner(&mut self, id: u64, owner: Option<AccountId>) {
        if let Some(slot) = self.owners.get_mut(&id) {
            *slot = owner;
        }
    }

    /// 접혀 있는 캐릭터들 (활성 제외, 번호 순). 저장이 읽는다.
    pub(crate) fn parked(&self) -> impl Iterator<Item = (u64, &Personal)> {
        self.parked.iter().map(|(&id, personal)| (id, personal))
    }

    /// 연결이 하나 열렸다. 이 캐릭터의 이전 연결은 밀려나고(`Lease::superseded`), 첫 연결이면 `Attach::first`.
    pub fn connect(&mut self, id: u64) -> Attach {
        self.connections.entry(id).or_insert_with(Link::new).open()
    }

    /// 연결이 하나 닫혔다. 이 캐릭터의 마지막 연결이었으면 `true`.
    pub fn disconnect(&mut self, id: u64) -> bool {
        let Some(link) = self.connections.get_mut(&id) else {
            return false;
        };
        let last = link.close();
        if last {
            self.connections.remove(&id);
        }
        last
    }

    /// 지금 연결이 있는가.
    pub fn is_connected(&self, id: u64) -> bool {
        self.connections.contains_key(&id)
    }

    /// 월드당 전투는 하나라(#516 전까지) 이미 다른 캐릭터가 쓰고 있으면 `false` 이고, 그 조우는 상태로만 남는다.
    pub fn try_begin_battle(&mut self, id: u64) -> bool {
        if self.battle_owner.is_some() {
            return false;
        }
        self.battle_owner = Some(id);
        true
    }

    /// 전투가 끝났거나 취소됐다.
    pub fn end_battle(&mut self) {
        self.battle_owner = None;
    }

    /// 전투 런타임이 만질 캐릭터 (진행 중인 전투가 없으면 기본 캐릭터).
    pub fn battle_focus(&self) -> u64 {
        self.battle_owner.unwrap_or(self.primary)
    }
}

impl WorldState {
    /// 새 캐릭터를 명부에 더한다. 번호가 이미 있으면 더하지 않고 `false`.
    pub fn admit(&mut self, personal: Personal, owner: Option<AccountId>) -> bool {
        let id = personal.character.id.0;
        if self.roster.owners.contains_key(&id) {
            return false;
        }
        self.roster.owners.insert(id, owner);
        self.roster.parked.insert(id, personal);
        true
    }

    /// `id` 를 활성으로 올린다 (이미 활성이면 아무것도 하지 않는다). 명부에 없으면 `false`.
    /// 예약 작업 큐의 초점도 함께 옮겨, 이 캐릭터가 거는 작업이 이 캐릭터의 것으로 적힌다.
    pub fn activate(&mut self, id: u64) -> bool {
        if self.roster.active == id {
            return true;
        }
        let Some(mut incoming) = self.roster.parked.remove(&id) else {
            return false;
        };
        incoming.swap_with(self);
        self.roster.parked.insert(self.roster.active, incoming);
        self.roster.active = id;
        self.jobs.set_focus(id);
        true
    }

    /// 캐릭터의 개인 상태를 빌려 본다 (활성이든 접혀 있든). 명부에 없으면 `None`.
    pub fn personal_of(&self, id: u64) -> Option<PersonalRef<'_>> {
        if id == self.roster.active {
            return Some(self.personal_ref());
        }
        self.roster.parked.get(&id).map(Personal::as_ref)
    }

    /// 캐릭터의 이름 (활성이든 접혀 있든).
    pub fn character_name(&self, id: u64) -> Option<&str> {
        if id == self.roster.active {
            return Some(self.character.name.as_str());
        }
        let personal = self.roster.parked.get(&id)?;
        Some(personal.character.name.as_str())
    }

    /// 이름이 같은 첫 캐릭터 (번호 순).
    pub fn character_named(&self, name: &str) -> Option<u64> {
        self.roster
            .ids()
            .find(|&id| self.character_name(id) == Some(name))
    }

    /// `id` 를 잠깐 활성으로 올려 `work` 를 돌리고 원래 캐릭터로 돌아온다 (다른 캐릭터에게 알리는 이벤트를 남길 때).
    /// 명부에 없으면 `None`.
    pub fn with_character<R>(
        &mut self,
        id: u64,
        work: impl FnOnce(&mut WorldState) -> R,
    ) -> Option<R> {
        let previous = self.roster.active;
        if !self.activate(id) {
            return None;
        }
        let result = work(self);
        self.activate(previous);
        Some(result)
    }

    /// 모든 캐릭터의 이벤트 기록 (활성이 먼저, 그다음 접힌 순). 저장이 읽는다.
    pub fn event_logs(&self) -> impl Iterator<Item = (u64, &EventLog)> {
        once((self.roster.active, &self.events)).chain(
            self.roster
                .parked()
                .map(|(id, personal)| (id, &personal.events)),
        )
    }

    /// 캐릭터마다 마지막 이벤트 순번.
    pub fn event_marks(&self) -> BTreeMap<u64, EventSeq> {
        self.event_logs()
            .map(|(id, log)| (id, log.last_seq()))
            .collect()
    }

    /// 명부의 모든 캐릭터를 번호 순으로 한 번씩 활성으로 올려 `work` 를 돌리고 원래 활성 캐릭터로 돌아온다
    /// (월드 사건처럼 모든 캐릭터의 기록에 남아야 하는 일, 재시작 때 캐릭터마다 하는 일).
    pub fn for_each_character(&mut self, mut work: impl FnMut(&mut WorldState)) {
        let previous = self.roster.active;
        let ids: Vec<u64> = self.roster.ids().collect();
        for id in ids {
            self.activate(id);
            work(self);
        }
        self.activate(previous);
    }

    /// 기본 캐릭터를 활성으로 되돌린다 (월드 액터가 작업 하나를 끝낼 때마다).
    pub fn focus_primary(&mut self) {
        let primary = self.roster.primary;
        self.activate(primary);
    }
}

#[cfg(test)]
mod tests;
