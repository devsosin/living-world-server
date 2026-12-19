//! 예약 작업 큐: 게임 시각이 되면 처리할 작업을 `(만기, 등록 번호)` 순으로 든다. 같은 시각이면 등록 순서라 결정론이다.
//! 메모리 큐이고, 영속은 `persist` 가 `entries`/`restore` 로 저장소 포트에 맡긴다.

use std::collections::BTreeMap;

use living_world_domain::time::GameTime;

/// 예약할 수 있는 작업의 종류. 처리는 액터 안에서 일반 행동과 같은 확정 경로로 한다.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobKind {
    /// 이동 도착: 위치 확정, 도착 이벤트, 마지막 조각 조우 판정.
    MoveArrival,
    /// 이동 중 10 게임분 조우 판정 (다음 한 번만 예약해 두고, 처리하면서 다음 것을 예약한다).
    EncounterCheck,
    /// 주변 갱신 (D-010): 멈춰 있어도 게임 10분마다 `nearby_updated` 를 요청한다. 월드가 시작할 때 한 번 예약하면
    /// 처리하면서 스스로 다음을 예약한다. 이동과 무관해 취소하지 않는다.
    NearbyRefresh,
    /// 세력 틱 (SRV-39): 세력 자원 갱신과 Chief 결정. 처리기가 생기기 전에는 아무 일도 하지 않는다.
    FactionTick,
    /// 사건 단계 전환 (SRV-40). 처리기가 생기기 전에는 아무 일도 하지 않는다.
    EventStage,
    /// 전쟁 단계 (SRV-41): `rules::war` 한 단계. 처리기가 생기기 전에는 아무 일도 하지 않는다.
    WarStage,
    /// 이동 중 수단 전환 (SRV-44): 달리다 스태미나가 바닥나는 시각에 걷기로 돌아온다.
    ModeSwitch,
    /// 휴식 완료 (SRV-61): HP·MP 가 가득 차는 시각에 휴식을 끝낸다. 이동·전투로 끊기면 취소한다.
    RestEnd,
    /// 부대 일일 정산 (SRV-80, D-033): 게임 자정마다 급여·식량을 치르고 사기를 바꾼다. 처리하면서 스스로 다음 자정을 예약한다.
    UpkeepTick,
    /// 자동 발견 탐색 게이지 틱 (SRV-137, D-097): 게임 10분마다 캐릭터의 게이지를 올린다. 처리하면서 스스로 다음을 예약한다.
    ExplorationTick,
    /// 자동 수련 타격 (design/34 C): 켜 있는 동안 쿨다운 간격으로 허수아비를 치고 스스로 다음을 예약한다.
    AutoTrainTick,
}

impl JobKind {
    /// 캐릭터 한 명의 일인가 (그 캐릭터를 활성으로 올려 처리한다). 아니면 월드 공유 작업이라 기본 캐릭터로 처리한다.
    pub fn is_personal(self) -> bool {
        matches!(
            self,
            JobKind::MoveArrival
                | JobKind::EncounterCheck
                | JobKind::NearbyRefresh
                | JobKind::ModeSwitch
                | JobKind::RestEnd
                | JobKind::UpkeepTick
                | JobKind::ExplorationTick
                | JobKind::AutoTrainTick
        )
    }

    /// 저장용 이름.
    pub fn as_str(self) -> &'static str {
        match self {
            JobKind::MoveArrival => "move_arrival",
            JobKind::EncounterCheck => "encounter_check",
            JobKind::NearbyRefresh => "nearby_refresh",
            JobKind::FactionTick => "faction_tick",
            JobKind::EventStage => "event_stage",
            JobKind::WarStage => "war_stage",
            JobKind::ModeSwitch => "mode_switch",
            JobKind::RestEnd => "rest_end",
            JobKind::UpkeepTick => "upkeep_tick",
            JobKind::ExplorationTick => "exploration_tick",
            JobKind::AutoTrainTick => "auto_train_tick",
        }
    }

    /// 저장한 이름에서 되살린다 (모르는 이름이면 `None`).
    pub fn parse(name: &str) -> Option<JobKind> {
        match name {
            "move_arrival" => Some(JobKind::MoveArrival),
            "encounter_check" => Some(JobKind::EncounterCheck),
            "nearby_refresh" => Some(JobKind::NearbyRefresh),
            "faction_tick" => Some(JobKind::FactionTick),
            "event_stage" => Some(JobKind::EventStage),
            "war_stage" => Some(JobKind::WarStage),
            "mode_switch" => Some(JobKind::ModeSwitch),
            "rest_end" => Some(JobKind::RestEnd),
            "upkeep_tick" => Some(JobKind::UpkeepTick),
            "exploration_tick" => Some(JobKind::ExplorationTick),
            "auto_train_tick" => Some(JobKind::AutoTrainTick),
            _ => None,
        }
    }
}

/// 예약된 작업 한 건: 만기 게임 시각, 종류, 등록 번호(`seq`, 같은 시각의 타이브레이크).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScheduledJob {
    pub due: GameTime,
    pub kind: JobKind,
    pub seq: u64,
    /// 이 작업의 캐릭터 (개인 작업만). 옛 저장본은 비어 있다: `JobQueue::adopt` 가 기본 캐릭터로 채운다.
    pub owner: Option<u64>,
}

/// 완료 시각 순 작업 큐. 같은 시각이면 등록 순서다.
/// 개인 작업은 등록한 순간의 초점(활성 캐릭터)의 것으로 적혀, 한 캐릭터의 취소가 다른 캐릭터의 예약을 지우지 않는다.
#[derive(Debug, Default)]
pub struct JobQueue {
    jobs: BTreeMap<(GameTime, u64), (JobKind, Option<u64>)>,
    registered: u64,
    /// 지금 작업을 거는 캐릭터 (`WorldState::activate` 가 옮긴다).
    focus: Option<u64>,
    /// 전투 중이라 개인 시간이 멈춘 캐릭터와 멈춘 게임 시각. 월드 시계는 흐르지만 이 캐릭터의 예약은 처리하지 않고,
    /// 풀릴 때 멈춘 만큼 뒤로 민다 (D-188: 전투하는 사람의 시간만 정지).
    held: BTreeMap<u64, GameTime>,
}

impl JobQueue {
    pub fn new() -> JobQueue {
        JobQueue::default()
    }

    /// 초점을 옮긴다: 이후 등록·취소하는 개인 작업은 이 캐릭터의 것이다.
    pub fn set_focus(&mut self, id: u64) {
        self.focus = Some(id);
    }

    /// 주인이 비어 있는 개인 작업(옛 저장본·시작 예약)을 `primary` 의 것으로 채우고 초점을 `primary` 로 둔다.
    pub fn adopt(&mut self, primary: u64) {
        self.focus = Some(primary);
        for (kind, owner) in self.jobs.values_mut() {
            if kind.is_personal() {
                owner.get_or_insert(primary);
            }
        }
    }

    /// `due` 에 처리할 작업을 등록한다.
    pub fn schedule(&mut self, due: GameTime, kind: JobKind) {
        self.registered += 1;
        let owner = self.focus.filter(|_| kind.is_personal());
        self.jobs.insert((due, self.registered), (kind, owner));
    }

    /// 해당 종류의 예약을 지운다 (이동 취소). 개인 작업은 초점 캐릭터의 것만 지운다.
    pub fn cancel(&mut self, kind: JobKind) {
        let focus = self.focus;
        self.jobs.retain(|_, (queued, owner)| {
            *queued != kind || (kind.is_personal() && *owner != focus)
        });
    }

    /// 완료 시각이 `now` 이하인 가장 이른 작업과 그 예정 시각을 꺼낸다. 시간이 멈춘 캐릭터의 작업은 건너뛴다.
    pub fn pop_due(&mut self, now: GameTime) -> Option<ScheduledJob> {
        let key = self
            .jobs
            .iter()
            .take_while(|((due, _), _)| *due <= now)
            .find(|(_, (_, owner))| !self.is_held(*owner))
            .map(|(&key, _)| key)?;
        self.jobs.remove(&key).map(|(kind, owner)| ScheduledJob {
            due: key.0,
            kind,
            seq: key.1,
            owner,
        })
    }

    /// 다음 완료 시각 (시간이 멈춘 캐릭터의 작업은 세지 않는다).
    pub fn next_due(&self) -> Option<GameTime> {
        self.jobs
            .iter()
            .find(|(_, (_, owner))| !self.is_held(*owner))
            .map(|(&(due, _), _)| due)
    }

    /// `owner` 의 개인 시간을 `at` 에서 멈춘다 (전투 시작). 이미 멈춰 있으면 처음 시각을 지킨다.
    pub fn hold(&mut self, owner: u64, at: GameTime) {
        self.held.entry(owner).or_insert(at);
    }

    /// `owner` 의 개인 시간을 다시 흐르게 한다 (전투 끝): 멈춘 동안 흐른 게임 시간만큼 이 캐릭터의 예약을 뒤로 민다.
    /// 멈춰 있지 않았으면 아무것도 하지 않는다.
    pub fn release(&mut self, owner: u64, now: GameTime) {
        let Some(since) = self.held.remove(&owner) else {
            return;
        };
        let shift = now.0.saturating_sub(since.0);
        if shift == 0 {
            return;
        }
        let moved: Vec<(GameTime, u64)> = self
            .jobs
            .iter()
            .filter(|(_, (_, job_owner))| *job_owner == Some(owner))
            .map(|(&key, _)| key)
            .collect();
        for key in moved {
            if let Some(job) = self.jobs.remove(&key) {
                self.jobs.insert((GameTime(key.0.0 + shift), key.1), job);
            }
        }
    }

    /// 이 작업 주인의 시간이 멈춰 있는가.
    fn is_held(&self, owner: Option<u64>) -> bool {
        owner.is_some_and(|owner| self.held.contains_key(&owner))
    }

    /// 대기 중인 작업을 처리 순서대로 `ScheduledJob` 으로 (영속용).
    pub fn entries(&self) -> Vec<ScheduledJob> {
        self.jobs
            .iter()
            .map(|(&(due, seq), &(kind, owner))| ScheduledJob {
                due,
                kind,
                seq,
                owner,
            })
            .collect()
    }

    /// 지금까지 등록한 작업 수 (다음 등록 번호의 바탕).
    pub fn registered(&self) -> u64 {
        self.registered
    }

    /// 저장한 작업과 등록 수로 큐를 되살린다.
    pub fn restore(entries: impl IntoIterator<Item = ScheduledJob>, registered: u64) -> JobQueue {
        let jobs: BTreeMap<_, _> = entries
            .into_iter()
            .map(|job| ((job.due, job.seq), (job.kind, job.owner)))
            .collect();
        let registered = jobs
            .keys()
            .map(|&(_, ordinal)| ordinal)
            .fold(registered, u64::max);
        JobQueue {
            jobs,
            registered,
            focus: None,
            held: BTreeMap::new(),
        }
    }

    /// 대기 중인 작업 수.
    pub fn len(&self) -> usize {
        self.jobs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.jobs.is_empty()
    }
}

#[cfg(test)]
mod tests;
