//! 예약 작업 큐: 게임 시각이 되면 처리할 작업을 완료 시각 순으로 든다 (메모리, 영속은 PHASE 1).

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
}

impl JobKind {
    /// 저장용 이름.
    pub fn as_str(self) -> &'static str {
        match self {
            JobKind::MoveArrival => "move_arrival",
            JobKind::EncounterCheck => "encounter_check",
            JobKind::NearbyRefresh => "nearby_refresh",
        }
    }

    /// 저장한 이름에서 되살린다 (모르는 이름이면 `None`).
    pub fn parse(name: &str) -> Option<JobKind> {
        match name {
            "move_arrival" => Some(JobKind::MoveArrival),
            "encounter_check" => Some(JobKind::EncounterCheck),
            "nearby_refresh" => Some(JobKind::NearbyRefresh),
            _ => None,
        }
    }
}

/// 완료 시각 순 작업 큐. 같은 시각이면 등록 순서다.
#[derive(Debug, Default)]
pub struct JobQueue {
    jobs: BTreeMap<(GameTime, u64), JobKind>,
    registered: u64,
}

impl JobQueue {
    pub fn new() -> JobQueue {
        JobQueue::default()
    }

    /// `due` 에 처리할 작업을 등록한다.
    pub fn schedule(&mut self, due: GameTime, kind: JobKind) {
        self.registered += 1;
        self.jobs.insert((due, self.registered), kind);
    }

    /// 해당 종류의 예약을 모두 지운다 (이동 취소).
    pub fn cancel(&mut self, kind: JobKind) {
        self.jobs.retain(|_, queued| *queued != kind);
    }

    /// 완료 시각이 `now` 이하인 가장 이른 작업과 그 예정 시각을 꺼낸다.
    pub fn pop_due(&mut self, now: GameTime) -> Option<(GameTime, JobKind)> {
        let (&key, _) = self.jobs.first_key_value()?;
        if key.0 > now {
            return None;
        }
        self.jobs.remove(&key).map(|kind| (key.0, kind))
    }

    /// 다음 완료 시각.
    pub fn next_due(&self) -> Option<GameTime> {
        self.jobs.first_key_value().map(|((due, _), _)| *due)
    }

    /// 대기 중인 작업을 처리 순서대로 `(만기, 등록 번호, 종류)` 로 (영속용).
    pub fn entries(&self) -> Vec<(GameTime, u64, JobKind)> {
        self.jobs
            .iter()
            .map(|(&(due, ordinal), &kind)| (due, ordinal, kind))
            .collect()
    }

    /// 지금까지 등록한 작업 수 (다음 등록 번호의 바탕).
    pub fn registered(&self) -> u64 {
        self.registered
    }

    /// 저장한 작업과 등록 수로 큐를 되살린다.
    pub fn restore(
        entries: impl IntoIterator<Item = (GameTime, u64, JobKind)>,
        registered: u64,
    ) -> JobQueue {
        let jobs: BTreeMap<_, _> = entries
            .into_iter()
            .map(|(due, ordinal, kind)| ((due, ordinal), kind))
            .collect();
        let registered = jobs
            .keys()
            .map(|&(_, ordinal)| ordinal)
            .fold(registered, u64::max);
        JobQueue { jobs, registered }
    }

    /// 대기 중인 작업 수.
    pub fn len(&self) -> usize {
        self.jobs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.jobs.is_empty()
    }
}
