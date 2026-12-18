//! 이동 통계 로그 (SRV-52): 이동 구간마다 시작·끝을 `tracing` (target `trip`) 으로 남긴다.
//! 경로, 게임 소요, 기본 배속(6배속)의 실제 소요 환산, 끝난 까닭(도착·취소·조우와 조우 경위)과 출발 뒤 경과.
//! 전투 뒤 이어 간 이동은 새 구간이라 "출발 뒤 경과" 가 곧 직전 조우와의 간격이다. 개인정보·토큰은 없다.

use living_world_domain::time::{GameTime, SECONDS_PER_MINUTE};
use living_world_protocol::EncounterSource;
use living_world_rules::movement::{Travel, TravelKind};

use crate::clock::DEFAULT_TIME_SCALE;

/// 이동 구간이 끝난 모습.
#[derive(Debug, Clone, Copy)]
pub(super) enum TripEnd {
    /// 도착 (도착 지점 접촉이 있었으면 그 경위).
    Arrived(Option<EncounterSource>),
    Cancelled,
    /// 낮은 HP 로 접촉 전에 멈췄다 (D-024).
    LowHpPause,
    /// 이동 중 조우로 멈췄다.
    Encounter(EncounterSource),
    /// 같이 가던 파티원의 조우로 멈췄다 (판정은 파티 단위로 한 번이다).
    PartyEncounter,
}

/// 이동 구간이 시작됐다 (`after_interruption` 은 조우·전투로 끊긴 이동 뒤에 이어 간 구간).
pub(super) fn started(travel: &Travel, after_interruption: bool) {
    let minutes = travel.total_seconds() / SECONDS_PER_MINUTE;
    tracing::info!(
        target: "trip",
        phase = "start",
        route = %label(travel),
        after_interruption,
        game_minutes = minutes,
        real_minutes_at_default_scale = real_minutes(minutes),
        "이동 구간 시작"
    );
}

/// 이동 구간이 `at` 에 끝났다.
pub(super) fn ended(travel: &Travel, at: GameTime, end: TripEnd) {
    let minutes = at.seconds_since(travel.departed_at) / SECONDS_PER_MINUTE;
    let source = match end {
        TripEnd::Arrived(Some(source)) | TripEnd::Encounter(source) => Some(source_name(source)),
        TripEnd::Arrived(None)
        | TripEnd::Cancelled
        | TripEnd::LowHpPause
        | TripEnd::PartyEncounter => None,
    };
    let how = match end {
        TripEnd::Arrived(_) => "arrived",
        TripEnd::Cancelled => "cancelled",
        TripEnd::LowHpPause => "low_hp_pause",
        TripEnd::Encounter(_) => "encounter",
        TripEnd::PartyEncounter => "party_encounter",
    };
    tracing::info!(
        target: "trip",
        phase = "end",
        route = %label(travel),
        end = how,
        encounter_source = source,
        game_minutes = minutes,
        real_minutes_at_default_scale = real_minutes(minutes),
        "이동 구간 끝"
    );
}

fn label(travel: &Travel) -> String {
    match &travel.kind {
        TravelKind::Route { route, .. } => route.0.clone(),
        TravelKind::Free => "free".to_owned(),
    }
}

fn source_name(source: EncounterSource) -> &'static str {
    match source {
        EncounterSource::Ambush => "ambush",
        EncounterSource::Noticed => "noticed",
        EncounterSource::Approach => "approach",
        EncounterSource::Dungeon => "dungeon",
    }
}

fn real_minutes(game_minutes: u64) -> f64 {
    game_minutes as f64 / DEFAULT_TIME_SCALE
}
