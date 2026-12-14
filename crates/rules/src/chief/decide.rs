//! 결정: 허용 행동을 나열하고 효용(+난수 흩뜨리기)이 가장 높은 것을 고른다.

use living_world_domain::faction::Faction;

use super::constants::JITTER;
use super::types::{ActionEffect, ChiefAction, ChiefDecision, ChiefWorld, SupplyKind};
use super::utility::utility;
use super::validate::validate;
use crate::random::RandomSource;

/// 지금 확정할 수 있는 행동과 그 효과를 정해진 순서(대기, 정찰, 공격, 협상, 보급)로 나열한다.
pub fn allowed_actions(
    faction: &Faction,
    world: &ChiefWorld<'_>,
) -> Vec<(ChiefAction, ActionEffect)> {
    let mut candidates = vec![ChiefAction::Wait];
    let targets = || {
        world
            .factions
            .iter()
            .map(|other| other.id.clone())
            .filter(|id| id != &faction.id)
    };
    candidates.extend(targets().map(|target| ChiefAction::Scout { target }));
    candidates.extend(targets().map(|target| ChiefAction::Attack { target }));
    candidates.extend(targets().map(|target| ChiefAction::Negotiate { target }));
    candidates.push(ChiefAction::Supply {
        kind: SupplyKind::Food,
    });
    candidates.push(ChiefAction::Supply {
        kind: SupplyKind::Troops,
    });
    candidates
        .into_iter()
        .filter_map(|action| {
            let effect = validate(faction, &action, world).ok()?;
            Some((action, effect))
        })
        .collect()
}

/// 세력의 다음 행동을 고른다. 같은 세력·월드·난수 상태면 같은 결정이고, 대기는 늘 허용이라 결정은 항상 있다.
/// 후보마다 난수를 하나씩(나열 순서대로) 써서 효용에 작은 가산을 더한다. 동점이면 앞선 후보.
pub fn decide(
    faction: &Faction,
    world: &ChiefWorld<'_>,
    rng: &mut dyn RandomSource,
) -> ChiefDecision {
    let mut best: Option<ChiefDecision> = None;
    let mut best_score = i64::MIN;
    for (action, effect) in allowed_actions(faction, world) {
        let base = utility(faction, &action, world);
        let jitter = (rng.next_unit() * JITTER as f64) as i64;
        if base + jitter > best_score {
            best_score = base + jitter;
            best = Some(ChiefDecision {
                action,
                effect,
                utility: base,
            });
        }
    }
    best.unwrap_or(ChiefDecision {
        action: ChiefAction::Wait,
        effect: ActionEffect::default(),
        utility: 0,
    })
}
