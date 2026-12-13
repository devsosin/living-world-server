//! 이동 서술 장부 (D-013): 빈도 제한과 "이미 말한 것" 기록. 모두 게임 시각 기준이라 배속과 무관하다.
//! 작게 둔다 — 서술 판정에 필요한 마지막 시각·개체별 기록·이동당 기록뿐이다.

use std::collections::{HashMap, HashSet};

use living_world_domain::ids::LocationId;
use living_world_domain::map::Terrain;
use living_world_domain::roamer::RoamerId;
use living_world_domain::time::GameTime;
use living_world_protocol::NarrationTrigger;
use living_world_rules::perception::DayPhase;

/// 이동 서술 기록.
#[derive(Debug, Default)]
pub struct TravelLog {
    /// 마지막 서술 시각 (캐릭터 전체 한 줄 간격).
    pub last_line: Option<GameTime>,
    /// 종류별 마지막 서술 시각 (지형 바뀜·흔적).
    pub last_by_trigger: HashMap<NarrationTrigger, GameTime>,
    /// 여행자 개체별 마지막 서술 시각.
    pub travellers: HashMap<RoamerId, GameTime>,
    /// 시간대 문장을 마지막으로 낸 날 (시간대 경계마다 하루 1회).
    pub phase_days: HashMap<DayPhase, u64>,
    /// 계기별 마지막 변형 번호 (같은 문장이 연달아 나오지 않게).
    pub last_variant: HashMap<NarrationTrigger, usize>,
    /// 지금 이동의 기록.
    pub walk: Walk,
}

impl TravelLog {
    /// 새 이동을 시작한다: 이동당 기록을 비우고 지금의 지형·시간대를 "이미 아는 것" 으로 둔다.
    pub fn begin_walk(&mut self, now: GameTime, terrain: Option<Terrain>) {
        self.walk = Walk {
            checked_until: Some(now),
            announced_terrain: terrain,
            announced_phase: Some(DayPhase::at(now)),
            ..Walk::default()
        };
    }
}

/// 이동 하나의 기록.
#[derive(Debug, Default)]
pub struct Walk {
    /// 여기까지 계기를 살폈다 (이동 중이 아니면 `None`).
    pub checked_until: Option<GameTime>,
    /// 마지막으로 말한 지형·시간대 (지금과 다를 때만 말한다).
    pub announced_terrain: Option<Terrain>,
    pub announced_phase: Option<DayPhase>,
    /// 이 이동에서 이미 말한 장소.
    pub landmarks: HashSet<LocationId>,
    /// 진행 서술 횟수.
    pub progress_lines: u8,
    /// 이 이동에서 낸 줄 수.
    pub lines: u32,
}
