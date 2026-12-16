//! Chief 가 보는 입력: 위험도(0~100)와 교역로 차단 여부. 엔진의 세력 틱과 AI 입력 요약(ai-worker)이 같은 계산을 쓴다.

use living_world_domain::event::{EventState, WorldEvent, template};
use living_world_domain::ids::FactionId;
use living_world_domain::map::Region;
use living_world_domain::territory::Territory;

use super::constants::{RISK_PER_DANGER, RISK_PER_EVENT_BONUS};

/// 통제하는 영토의 지역 위험도와 진행 중 사건의 가산에서 계산한다: `(위험도, 교역로 차단 여부)`.
pub fn chief_inputs(
    territories: &[Territory],
    events: &[WorldEvent],
    regions: &[Region],
    faction: &FactionId,
) -> (u8, bool) {
    let mut risk = 0u8;
    let mut blocked = false;
    for territory in territories.iter().filter(|t| &t.controller == faction) {
        let danger = regions
            .iter()
            .find(|r| r.id == territory.region)
            .map_or(0, |r| r.danger);
        let mut bonus = 0u8;
        for event in events
            .iter()
            .filter(|e| e.state == EventState::Active && e.region == territory.region)
        {
            if let Some(t) = template(&event.template.0) {
                bonus = bonus.saturating_add(t.risk_bonus);
                blocked |= t.trade_restricted;
            }
        }
        let here = danger
            .saturating_mul(RISK_PER_DANGER)
            .saturating_add(bonus.saturating_mul(RISK_PER_EVENT_BONUS));
        risk = risk.max(here.min(100));
    }
    (risk, blocked)
}
