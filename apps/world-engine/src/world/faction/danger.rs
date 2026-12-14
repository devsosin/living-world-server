//! 지역 위험도 가산: 세력·사건 상태에서 조우 판정이 쓸 가산을 만든다 (SRV-41, open-questions 101).
//! 가산은 저장하지 않고 매번 현재 상태에서 계산한다: 영토가 넘어가거나 사건이 끝나면 다음 판정부터 바로 달라진다.
//! 가설: 진행 중인 적대 사건은 템플릿의 `risk_bonus` 만큼, 안정도가 낮은 영토(점령 직후 30)는 1 만큼 그 지역을 더 위험하게 한다.

use living_world_domain::event::{EventState, template};
use living_world_rules::movement::{DangerBonus, region_bonus};

use super::state::Politics;

/// 가산이 있는 지역만 담아 돌려준다 (영토 순서).
pub(in crate::world) fn danger_bonuses(politics: &Politics) -> Vec<DangerBonus> {
    politics
        .territories
        .iter()
        .filter_map(|territory| {
            let event_risk = politics
                .events
                .iter()
                .filter(|e| e.state == EventState::Active && e.region == territory.region)
                .filter_map(|e| template(&e.template.0))
                .filter(|t| t.hostile)
                .fold(0u8, |sum, t| sum.saturating_add(t.risk_bonus));
            let bonus = region_bonus(event_risk, territory.stability);
            (bonus > 0).then(|| DangerBonus {
                region: territory.region.clone(),
                bonus,
            })
        })
        .collect()
}
