//! 이동 서술 계기 판정 (D-013): 한 시점에서 말할 만한 것이 있는지 본다. 상태를 바꾸지 않는다.
//! 모두 "수준" 판정이다 — 조건이 계속 참이면 빈도 제한이 풀릴 때까지 기다렸다가 말한다.

use living_world_domain::ids::LocationId;
use living_world_domain::map::{Bearing, MapPoint, Terrain};
use living_world_domain::roamer::{Attitude, RoamerId, RoamerKind, Tier};
use living_world_domain::time::{GameTime, SECONDS_PER_MINUTE};
use living_world_protocol::{Narration, NarrationTrigger};
use living_world_rules::movement::Travel;
use living_world_rules::perception::{DayPhase, Perception, SightKind, Subject};
use living_world_rules::random::{RandomSource, SeededRandom};

use super::travel_text as words;
use crate::world::constants::{
    LANDMARK_PASS_KM, PROGRESS_MIN_TOTAL_KM, PROGRESS_STEPS, SIGN_AHEAD_TURNS,
    SIGN_LINE_GAP_MINUTES, TERRAIN_LINE_GAP_MINUTES, TRAVELLER_LINE_GAP_MINUTES, TRAVELLER_MEET_KM,
    VARIANT_MIX,
};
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
    traveller(m)
        .or_else(|| sign(m))
        .or_else(|| landmark(m))
        .or_else(|| time_of_day(m))
        .or_else(|| terrain(m))
        .or_else(|| progress(m))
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

/// 중립·우호 개체가 가까이(가까움 단계, 1.5 km 안) 왔을 때.
fn traveller(m: &Moment<'_>) -> Option<Line> {
    let log = &m.state.travel_log;
    m.perception.sightings.iter().find_map(|sighting| {
        let Subject::Roamer(id) = sighting.subject else {
            return None;
        };
        let kind = match sighting.kind {
            SightKind::Roamer(kind) if kind != RoamerKind::MonsterGroup => kind,
            _ => return None,
        };
        let meeting = sighting.tier == Tier::Near
            && sighting.distance_km <= TRAVELLER_MEET_KM
            && sighting.attitude != Attitude::Hostile
            && gap_passed(
                log.travellers.get(&id).copied(),
                m.at,
                TRAVELLER_LINE_GAP_MINUTES,
            );
        meeting.then(|| {
            let variant = choose(
                m,
                NarrationTrigger::TravellerSeen,
                u64::from(id.0) + kind as u64,
            );
            let text = words::traveller_meeting(&sighting.label, sighting.bearing, variant);
            let mut narration = base(NarrationTrigger::TravellerSeen, text);
            narration.variant = Some("meeting".to_owned());
            Line {
                narration,
                mark: Mark::Traveller(id),
                variant,
            }
        })
    })
}

/// 진행 방향 앞쪽(±45°)의 몬스터 흔적. 방위만 말한다.
fn sign(m: &Moment<'_>) -> Option<Line> {
    let last = m
        .state
        .travel_log
        .last_by_trigger
        .get(&NarrationTrigger::SignAhead);
    let heading = m.heading?;
    if !gap_passed(last.copied(), m.at, SIGN_LINE_GAP_MINUTES) {
        return None;
    }
    let sighting =
        m.perception.sightings.iter().find(|s| {
            s.tier == Tier::Sign && heading.turns_between(s.bearing) <= SIGN_AHEAD_TURNS
        })?;
    let variant = choose(m, NarrationTrigger::SignAhead, 0);
    let text = words::sign_ahead(&sighting.label, sighting.bearing, variant);
    Some(Line {
        narration: base(NarrationTrigger::SignAhead, text),
        mark: Mark::Sign,
        variant,
    })
}

/// 지나는 장소 (출발지·목적지 근처는 이동 서술이 따로 있어 뺀다). 이동당 장소마다 1회.
fn landmark(m: &Moment<'_>) -> Option<Line> {
    let start = m.travel.path.points.first().copied()?;
    let end = m.travel.destination();
    let location = m
        .state
        .map
        .locations
        .iter()
        .filter(|l| !m.state.travel_log.walk.landmarks.contains(&l.id))
        .filter(|l| l.point.distance(start) > LANDMARK_PASS_KM)
        .filter(|l| l.point.distance(end) > LANDMARK_PASS_KM)
        .filter(|l| l.point.distance(m.point) <= LANDMARK_PASS_KM)
        .min_by(|a, b| {
            a.point
                .distance(m.point)
                .total_cmp(&b.point.distance(m.point))
        })?;
    let variant = choose(m, NarrationTrigger::LandmarkPassed, 0);
    let bearing = Bearing::between(m.point, location.point);
    let mut narration = base(
        NarrationTrigger::LandmarkPassed,
        words::landmark_passed(&location.name, bearing, variant),
    );
    narration.location_id = Some(location.id.clone());
    Some(Line {
        narration,
        mark: Mark::Landmark(location.id.clone()),
        variant,
    })
}

/// 시간대가 바뀌었을 때 (같은 시간대 문장은 하루 1회).
fn time_of_day(m: &Moment<'_>) -> Option<Line> {
    let walk = &m.state.travel_log.walk;
    let phase = DayPhase::at(m.at);
    let day = m.at.0 / (24 * 3_600);
    if walk.announced_phase == Some(phase)
        || m.state.travel_log.phase_days.get(&phase) == Some(&day)
    {
        return None;
    }
    let variant = choose(m, NarrationTrigger::TimeOfDay, 0);
    Some(Line {
        narration: base(
            NarrationTrigger::TimeOfDay,
            words::time_of_day(phase, variant).to_owned(),
        ),
        mark: Mark::Phase(phase, day),
        variant,
    })
}

/// 지나는 칸의 지형이 이미 말한 지형과 다를 때.
fn terrain(m: &Moment<'_>) -> Option<Line> {
    let terrain = m.state.map.terrain.terrain_at(m.point)?;
    let log = &m.state.travel_log;
    let last = log.last_by_trigger.get(&NarrationTrigger::TerrainChange);
    if log.walk.announced_terrain == Some(terrain)
        || !gap_passed(last.copied(), m.at, TERRAIN_LINE_GAP_MINUTES)
    {
        return None;
    }
    let variant = choose(m, NarrationTrigger::TerrainChange, 0);
    let mut narration = base(
        NarrationTrigger::TerrainChange,
        words::terrain_change(terrain, variant).to_owned(),
    );
    narration.terrain = Some(terrain);
    Some(Line {
        narration,
        mark: Mark::Terrain(terrain),
        variant,
    })
}

/// 절반을 넘었을 때와 남은 길이 약 1/4 일 때 (이동당 최대 2회, 짧은 이동은 말하지 않는다).
fn progress(m: &Moment<'_>) -> Option<Line> {
    let done = m.state.travel_log.walk.progress_lines;
    let total = m.travel.path.total_distance_km();
    if done >= PROGRESS_STEPS || total < PROGRESS_MIN_TOTAL_KM {
        return None;
    }
    let remaining = remaining_km(m.travel, m.at);
    let quarter = remaining <= total / 4.0;
    if !quarter && (done > 0 || remaining > total / 2.0) {
        return None;
    }
    let rounded = ((remaining * 2.0).round() / 2.0).max(0.5);
    let variant = choose(m, NarrationTrigger::Progress, u64::from(quarter));
    let mut narration = base(
        NarrationTrigger::Progress,
        words::progress(!quarter, &format_km(rounded), variant),
    );
    narration.remaining_km = Some(rounded);
    Some(Line {
        narration,
        mark: Mark::Progress(if quarter { PROGRESS_STEPS } else { 1 }),
        variant,
    })
}

/// 경로를 따라 남은 거리 (km).
fn remaining_km(travel: &Travel, at: GameTime) -> f64 {
    let sample = travel.sample(at);
    let path = &travel.path;
    let Some(next) = path.points.get(sample.segment + 1) else {
        return 0.0;
    };
    let rest: f64 = path
        .segments
        .iter()
        .skip(sample.segment + 1)
        .map(|segment| segment.distance_km)
        .sum();
    sample.point.distance(*next) + rest
}

/// 4.0 → "4", 2.5 → "2.5".
fn format_km(km: f64) -> String {
    if (km - km.round()).abs() < 1e-9 {
        format!("{}", km.round() as u64)
    } else {
        format!("{km:.1}")
    }
}
