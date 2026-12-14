//! 행동 검증: 비용을 낼 수 있고 대상·외교 상태가 맞는지 보고 효과를 돌려준다. AI 제안도 같은 검증을 거친다.

use living_world_domain::faction::{Diplomacy, Faction};
use living_world_domain::ids::FactionId;

use super::constants::{
    ATTACK_FOOD_COST, ATTACK_MIN_TROOPS, NEGOTIATE_FOOD_COST, SCOUT_FOOD_COST, SUPPLY_FOOD_GAIN,
    SUPPLY_FOOD_TROOPS_COST, SUPPLY_TROOPS_FOOD_COST, SUPPLY_TROOPS_GAIN,
};
use super::errors::ChiefError;
use super::types::{
    ActionEffect, ChiefAction, ChiefWorld, DiplomacyChange, SupplyKind, Temperament,
};
use super::utility::{food_low, temperament_of};

/// 행동을 확정할 수 있으면 적용할 효과를, 아니면 이유를 돌려준다. 상태는 바꾸지 않는다.
///
/// # Errors
/// 자원 부족, 모르는·자기 자신 대상, 맞지 않는 외교 상태, 병력 상한.
pub fn validate(
    faction: &Faction,
    action: &ChiefAction,
    world: &ChiefWorld<'_>,
) -> Result<ActionEffect, ChiefError> {
    match action {
        ChiefAction::Wait => Ok(ActionEffect::default()),
        ChiefAction::Scout { target } => {
            other(faction, target, world)?;
            paid(faction, SCOUT_FOOD_COST, 0)
        }
        ChiefAction::Attack { target } => {
            let state = other(faction, target, world)?;
            if state == Diplomacy::Peace {
                return Err(ChiefError::WrongDiplomacy);
            }
            let mut effect = paid(faction, ATTACK_FOOD_COST, 0)?;
            enough_troops(faction, ATTACK_MIN_TROOPS)?;
            effect.diplomacy = Some(DiplomacyChange {
                with: target.clone(),
                to: Diplomacy::War,
            });
            Ok(effect)
        }
        ChiefAction::Negotiate { target } => {
            let state = other(faction, target, world)?;
            refuses_peace(target, world)?;
            let to = match state {
                Diplomacy::Peace => return Err(ChiefError::WrongDiplomacy),
                Diplomacy::Tension => Diplomacy::Peace,
                Diplomacy::War => Diplomacy::Tension,
            };
            let mut effect = paid(faction, NEGOTIATE_FOOD_COST, 0)?;
            effect.diplomacy = Some(DiplomacyChange {
                with: target.clone(),
                to,
            });
            Ok(effect)
        }
        ChiefAction::Supply {
            kind: SupplyKind::Food,
        } => {
            let mut effect = paid(faction, 0, SUPPLY_FOOD_TROOPS_COST)?;
            effect.food_gain = SUPPLY_FOOD_GAIN;
            Ok(effect)
        }
        ChiefAction::Supply {
            kind: SupplyKind::Troops,
        } => {
            let room = faction.troops_cap.saturating_sub(faction.resources.troops);
            if room == 0 {
                return Err(ChiefError::TroopsAtCap);
            }
            let mut effect = paid(faction, SUPPLY_TROOPS_FOOD_COST, 0)?;
            effect.troops_gain = SUPPLY_TROOPS_GAIN.min(room);
            Ok(effect)
        }
    }
}

/// 대상 세력이 있고 자기 자신이 아닌지 보고, 그 세력에 대한 외교 상태(기록이 없으면 긴장)를 돌려준다.
fn other(
    faction: &Faction,
    target: &FactionId,
    world: &ChiefWorld<'_>,
) -> Result<Diplomacy, ChiefError> {
    if target == &faction.id {
        return Err(ChiefError::SelfTarget);
    }
    if !world.factions.iter().any(|known| &known.id == target) {
        return Err(ChiefError::UnknownTarget(target.0.clone()));
    }
    Ok(faction.diplomacy_with(target).unwrap_or(Diplomacy::Tension))
}

/// 식량·병력 비용을 낼 수 있으면 비용만 담은 효과.
fn paid(faction: &Faction, food: u32, troops: u32) -> Result<ActionEffect, ChiefError> {
    if faction.resources.food < food {
        return Err(ChiefError::NotEnoughFood {
            need: food,
            have: faction.resources.food,
        });
    }
    enough_troops(faction, troops)?;
    Ok(ActionEffect {
        food_cost: food,
        troops_cost: troops,
        ..ActionEffect::default()
    })
}

fn enough_troops(faction: &Faction, need: u32) -> Result<(), ChiefError> {
    if faction.resources.troops < need {
        return Err(ChiefError::NotEnoughTroops {
            need,
            have: faction.resources.troops,
        });
    }
    Ok(())
}

/// 굶주린 약탈 세력은 협상을 받지 않는다 (배를 채우기 전에는 평화가 오래가지 않는다).
fn refuses_peace(target: &FactionId, world: &ChiefWorld<'_>) -> Result<(), ChiefError> {
    let Some(other) = world.factions.iter().find(|known| &known.id == target) else {
        return Ok(());
    };
    if temperament_of(&other.id) == Temperament::Raider && food_low(other) {
        return Err(ChiefError::Refused);
    }
    Ok(())
}
