//! 스킬 발견 평가: 서버가 확정한 사건 → 새로 발견된 스킬.

use living_world_domain::character::{Character, DISCOVERIES, DiscoveryCondition};
use living_world_domain::ids::SkillId;
use living_world_domain::item::WeaponType;

/// 발견 조건이 읽는 확정 사건. 엔진이 사건을 확정한 뒤 한 곳에서 넘긴다 (클라이언트·AI 는 일으킬 수 없다).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillEvent {
    /// 전투가 끝났다.
    BattleEnded {
        won: bool,
        /// 전투 중 가장 낮았던 플레이어 HP 비율(퍼센트, 0~100).
        lowest_hp_percent: u32,
        /// 장착한 무기 계열로 이 전투에서 적중한 횟수. 맨손·무기 없음은 `None`.
        weapon_hits: Option<(WeaponType, u32)>,
        /// 이 전투에서 맞은 횟수.
        hits_taken: u32,
        /// 부대 유닛과 함께 싸웠는가.
        with_army: bool,
    },
    /// 흔적을 조사했다 (`investigate_sign` 성공).
    SignInvestigated,
    /// 흔적 체인을 끝까지 따라가 장소를 발견했다.
    TrailChainCompleted,
    /// 포획을 시도했다 (성공·실패 무관).
    CaptureAttempted,
    /// 휴식이 끝났다. `hp_percent` 는 끝날 때의 HP 비율이 아니라 **휴식을 시작할 때**의 HP 비율이다.
    RestEnded { hp_percent: u32 },
    /// 상점 거래. `distinct` 는 서로 다른 거래로 세는가.
    Traded { distinct: bool },
}

/// 사건을 반영한다: 내부 누적 값을 갱신하고 새로 충족된 발견 조건의 스킬을 발견 상태로 만든다.
/// 새로 발견된 스킬 ID 를 조건표 순서대로 돌려준다 (같은 입력이면 같은 결과).
pub fn apply_event(character: &mut Character, event: &SkillEvent) -> Vec<SkillId> {
    record_counters(character, event);
    let mut discovered = Vec::new();
    for discovery in DISCOVERIES {
        let id = discovery.skill_id();
        if !character.has_skill(&id) && is_met(character, discovery.condition, event) {
            character.discover_skill(id.clone());
            discovered.push(id);
        }
    }
    discovered
}

fn record_counters(character: &mut Character, event: &SkillEvent) {
    let counters = &mut character.discovery_counters;
    match *event {
        SkillEvent::BattleEnded {
            won,
            hits_taken,
            with_army,
            ..
        } => {
            counters.hits_taken = counters.hits_taken.saturating_add(hits_taken);
            if won && with_army {
                counters.army_wins = counters.army_wins.saturating_add(1);
            }
        }
        SkillEvent::Traded { distinct: true } => {
            counters.distinct_trades = counters.distinct_trades.saturating_add(1);
        }
        _ => {}
    }
}

fn is_met(character: &Character, condition: DiscoveryCondition, event: &SkillEvent) -> bool {
    let counters = &character.discovery_counters;
    match (condition, event) {
        (
            DiscoveryCondition::WonBattleBelowHp { percent },
            SkillEvent::BattleEnded {
                won: true,
                lowest_hp_percent,
                ..
            },
        ) => *lowest_hp_percent < percent,
        (
            DiscoveryCondition::HitsInBattle { weapon, hits },
            SkillEvent::BattleEnded {
                weapon_hits: Some((used, count)),
                ..
            },
        ) => *used == weapon && *count >= hits,
        (DiscoveryCondition::HitsTaken { count }, SkillEvent::BattleEnded { .. }) => {
            counters.hits_taken >= count
        }
        (DiscoveryCondition::FirstSignInvestigated, SkillEvent::SignInvestigated) => true,
        (
            DiscoveryCondition::TrailChainCompleted { skill, mastery },
            SkillEvent::TrailChainCompleted,
        ) => character
            .mastery_of(&SkillId::new(skill))
            .is_some_and(|level| level >= mastery),
        (DiscoveryCondition::FirstCaptureAttempt, SkillEvent::CaptureAttempted) => true,
        (
            DiscoveryCondition::RestEndedBelowHp { percent },
            SkillEvent::RestEnded { hp_percent },
        ) => *hp_percent < percent,
        (DiscoveryCondition::ArmyWins { count }, SkillEvent::BattleEnded { .. }) => {
            counters.army_wins >= count
        }
        (DiscoveryCondition::DistinctTrades { count }, SkillEvent::Traded { .. }) => {
            counters.distinct_trades >= count
        }
        _ => false,
    }
}
