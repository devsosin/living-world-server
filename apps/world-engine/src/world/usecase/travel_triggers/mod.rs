//! 이동 서술 계기 판정 (D-013): 한 시점에서 말할 만한 것이 있는지 본다. 상태를 바꾸지 않는다.
//! 모두 "수준" 판정이다 — 조건이 계속 참이면 빈도 제한이 풀릴 때까지 기다렸다가 말한다.

mod landmark;
mod progress;
mod sign;
mod terrain;
mod time_of_day;
mod traveller;

use living_world_domain::ids::LocationId;
use living_world_domain::map::{Bearing, MapPoint, Terrain};
use living_world_domain::roamer::RoamerId;
use living_world_domain::time::{GameTime, SECONDS_PER_MINUTE};
use living_world_protocol::{Narration, NarrationTrigger};
use living_world_rules::movement::Travel;
use living_world_rules::perception::{DayPhase, Perception};
use living_world_rules::random::{RandomSource, SeededRandom};

use super::travel_text as words;
use crate::world::constants::VARIANT_MIX;
use crate::world::types::WorldState;

/// 서술 한 줄과, 말한 뒤 장부에 남길 것.
pub(super) struct Line {
    pub narration: Narration,
    pub mark: Mark,
    pub variant: usize,
}

/// 말한 뒤 장부에 적을 내용.
pub(super) enum Mark {
    Terrain(Terrain),
    Phase(DayPhase, u64),
    Landmark(LocationId),
    Traveller(RoamerId),
    Sign,
    Progress(u8),
}

/// 판정하는 한 시점.
pub(super) struct Moment<'a> {
    pub state: &'a WorldState,
    pub travel: &'a Travel,
    pub at: GameTime,
    pub point: MapPoint,
    /// 진행 방향 (멈춰 있으면 `None`).
    pub heading: Option<Bearing>,
    pub perception: &'a Perception,
}

/// 말할 것 하나: 우선순위는 만남 → 흔적 → 장소 → 시간대 → 지형 → 진행. 없으면 `None`.
pub(super) fn first_line(m: &Moment<'_>) -> Option<Line> {
    traveller::traveller(m)
        .or_else(|| sign::sign(m))
        .or_else(|| landmark::landmark(m))
        .or_else(|| time_of_day::time_of_day(m))
        .or_else(|| terrain::terrain(m))
        .or_else(|| progress::progress(m))
}

fn base(trigger: NarrationTrigger, text: String) -> Narration {
    Narration {
        trigger,
        terrain: None,
        location_id: None,
        remaining_km: None,
        variant: None,
        text,
    }
}

/// `last` 로부터 `minutes` 게임 분이 지났는가 (기록이 없으면 지났다).
fn gap_passed(last: Option<GameTime>, at: GameTime, minutes: u64) -> bool {
    last.is_none_or(|last| at.0 >= last.0 + minutes * SECONDS_PER_MINUTE)
}

/// 월드 시드·캐릭터·게임 분·계기·`salt` 에서 파생한 변형 번호. 직전과 같으면 다음 것으로 넘긴다.
fn choose(m: &Moment<'_>, trigger: NarrationTrigger, salt: u64) -> usize {
    let seed = m.state.world_seed
        ^ m.state.character.id.0.wrapping_mul(VARIANT_MIX)
        ^ (m.at.0 / SECONDS_PER_MINUTE).wrapping_mul(VARIANT_MIX.rotate_left(17))
        ^ (trigger as u64 + 1).wrapping_mul(VARIANT_MIX.rotate_left(33))
        ^ salt.wrapping_mul(VARIANT_MIX.rotate_left(49));
    let pick = (SeededRandom::new(seed).next_unit() * words::VARIANTS as f64) as usize;
    let pick = pick.min(words::VARIANTS - 1);
    match m.state.travel_log.last_variant.get(&trigger) {
        Some(last) if *last == pick => (pick + 1) % words::VARIANTS,
        _ => pick,
    }
}
