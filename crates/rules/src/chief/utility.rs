//! 행동의 효용 (밀리 단위 정수): 기본값 + 상황 가산점. 난수는 쓰지 않는다 (흩뜨리기는 `decide`).

use living_world_domain::faction::{Diplomacy, Faction};
use living_world_domain::ids::FactionId;

use super::constants::{
    ATTACK_ADVANTAGE_PER_PERCENT, ATTACK_NON_RAIDER, ATTACK_RAIDER, ATTACK_RAIDER_HUNGRY,
    ATTACK_TENSION, ATTACK_WAR, DEFAULT_TEMPERAMENT, FOOD_PER_TROOP_LOW, NEGOTIATE_DEFENDER,
    NEGOTIATE_TENSION, NEGOTIATE_TRADER, NEGOTIATE_WAR, RISK_HIGH, SCOUT_BASE, SCOUT_HOSTILE,
    SCOUT_RAIDER_HUNGRY, SUPPLY_BASE, SUPPLY_DEFENDER_RISK, SUPPLY_FOOD_LOW, SUPPLY_TRADE_BLOCKED,
    SUPPLY_TROOPS_HALF, TEMPERAMENTS, WAIT_BASE,
};
use super::types::{ChiefAction, ChiefWorld, SupplyKind, Temperament};

/// `action` 의 효용. 허용 여부는 보지 않는다 (`validate` 가 따로 거른다).
pub fn utility(faction: &Faction, action: &ChiefAction, world: &ChiefWorld<'_>) -> i64 {
    let temperament = temperament_of(&faction.id);
    let hungry = food_low(faction);
    match action {
        ChiefAction::Wait => WAIT_BASE,
        ChiefAction::Scout { target } => {
            let mut score = SCOUT_BASE;
            if hostile(faction, target) {
                score += SCOUT_HOSTILE;
            }
            if temperament == Temperament::Raider && hungry {
                score += SCOUT_RAIDER_HUNGRY;
            }
            score
        }
        ChiefAction::Attack { target } => {
            let mut score =
                advantage_percent(faction, target, world) * ATTACK_ADVANTAGE_PER_PERCENT;
            score += match faction.diplomacy_with(target) {
                Some(Diplomacy::War) => ATTACK_WAR,
                Some(Diplomacy::Tension) => ATTACK_TENSION,
                _ => 0,
            };
            if temperament == Temperament::Raider {
                score += ATTACK_RAIDER;
                if hungry {
                    score += ATTACK_RAIDER_HUNGRY;
                }
            } else {
                score += ATTACK_NON_RAIDER;
            }
            score
        }
        ChiefAction::Supply {
            kind: SupplyKind::Food,
        } => {
            let mut score = SUPPLY_BASE;
            if hungry {
                score += SUPPLY_FOOD_LOW;
            }
            if temperament == Temperament::Trader && world.trade_blocked {
                score += SUPPLY_TRADE_BLOCKED;
            }
            score
        }
        ChiefAction::Supply {
            kind: SupplyKind::Troops,
        } => {
            let mut score = SUPPLY_BASE;
            if temperament == Temperament::Defender && world.risk >= RISK_HIGH {
                score += SUPPLY_DEFENDER_RISK;
            }
            if faction.resources.troops < faction.troops_cap / 2 {
                score += SUPPLY_TROOPS_HALF;
            }
            score
        }
        ChiefAction::Negotiate { target } => {
            let mut score = match faction.diplomacy_with(target) {
                Some(Diplomacy::War) => NEGOTIATE_WAR,
                Some(Diplomacy::Tension) => NEGOTIATE_TENSION,
                _ => 0,
            };
            match temperament {
                Temperament::Trader => score += NEGOTIATE_TRADER,
                Temperament::Defender => score += NEGOTIATE_DEFENDER,
                Temperament::Raider => {}
            }
            score
        }
    }
}

/// 세력의 기질 (표에 없으면 기본값).
pub(super) fn temperament_of(id: &FactionId) -> Temperament {
    TEMPERAMENTS
        .iter()
        .find(|(name, _)| *name == id.0)
        .map_or(DEFAULT_TEMPERAMENT, |(_, temperament)| *temperament)
}

/// 병력 1 명당 식량이 임계값 아래인가.
pub(super) fn food_low(faction: &Faction) -> bool {
    u64::from(faction.resources.food)
        < u64::from(faction.resources.troops) * u64::from(FOOD_PER_TROOP_LOW)
}

fn hostile(faction: &Faction, target: &FactionId) -> bool {
    !matches!(
        faction.diplomacy_with(target),
        None | Some(Diplomacy::Peace)
    )
}

/// 상대 병력 대비 우세 (퍼센트 포인트): 병력이 같으면 0, 두 배면 100, 절반이면 -50. 상대를 모르면 0.
fn advantage_percent(faction: &Faction, target: &FactionId, world: &ChiefWorld<'_>) -> i64 {
    let Some(other) = world.factions.iter().find(|known| &known.id == target) else {
        return 0;
    };
    let mine = i64::from(faction.resources.troops);
    let theirs = i64::from(other.resources.troops.max(1));
    mine * 100 / theirs - 100
}
