//! 부대 일일 정산 (SRV-80, D-033 A): 게임 자정마다 급여·식량을 치르고 사기를 바꾼다. 규칙은 `rules::army::upkeep`
//! (순수)이고 이 모듈은 상태에 반영하고 이벤트를 남긴다. 따라잡기에서는 만기(`due`) 순서대로 한 번씩 재생된다.

use living_world_domain::EntityId;
use living_world_domain::ids::SkillId;
use living_world_domain::time::GameTime;
use living_world_protocol::{EventBody, MoraleReason, UpkeepPreview, UpkeepShortfall};
use living_world_rules::army::{
    MORALE_ABSENT_BELOW, MoraleCause, MoraleChange, UpkeepInput, settle_upkeep, upkeep_need,
};

use super::bond;
use super::emit::emit;
use super::josa::{attach, i_ga};
use super::leadership::led;
use crate::world::scheduler::JobKind;
use crate::world::types::WorldState;

/// 게임 하루(초).
pub(in crate::world) const SECONDS_PER_DAY: u64 = 86_400;

/// `from` 이후 첫 게임 자정(`from` 이 자정이면 그 다음 자정).
pub(in crate::world) fn next_midnight(from: GameTime) -> GameTime {
    GameTime((from.0 / SECONDS_PER_DAY + 1) * SECONDS_PER_DAY)
}

/// 일일 정산 한 번을 처리하고 다음 자정을 예약한다. 부대가 비면 아무 일도 하지 않는다 (이벤트·버전 변화 없음).
pub(in crate::world) fn run(state: &mut WorldState, due: GameTime) {
    state
        .jobs
        .schedule(GameTime(due.0 + SECONDS_PER_DAY), JobKind::UpkeepTick);
    if state.army.used_slots() == 0 {
        return;
    }
    let leadership = state
        .character
        .mastery_of(&SkillId::new("leadership"))
        .unwrap_or(0);
    let outcome = settle_upkeep(UpkeepInput {
        army: &state.army,
        gold: state.character.gold,
        food: state.character.food,
        leadership,
        led: led(state, state.army.used_slots()),
        day: due.0 / SECONDS_PER_DAY,
    });
    let names: Vec<(EntityId, String)> = state
        .army
        .units()
        .iter()
        .map(|unit| (unit.id, unit.name.clone()))
        .collect();
    let name_of = |id: EntityId| {
        names
            .iter()
            .find(|(unit, _)| *unit == id)
            .map_or_else(String::new, |(_, name)| name.clone())
    };
    state.character.gold = outcome.gold;
    state.character.food = outcome.food;
    state.army = outcome.army;
    emit(
        state,
        text_settled(outcome.wage_paid, outcome.food_used),
        EventBody::UpkeepSettled {
            wage_paid: outcome.wage_paid,
            food_used: outcome.food_used,
            unpaid: outcome.unpaid.clone(),
            starving: outcome.starving.clone(),
        },
    );
    for change in &outcome.morale {
        let name = name_of(change.unit);
        let warn = outcome.warned.contains(&change.unit);
        emit(
            state,
            text_morale(&name, change, warn),
            EventBody::UnitMoraleChanged {
                unit_id: change.unit,
                morale: change.morale,
                delta: change.delta,
                reason: reason(change.cause),
            },
        );
    }
    let bond_led = led(state, state.army.used_slots());
    for (id, event) in outcome.bond {
        bond::apply_led(state, id, event, bond_led, due.0 / SECONDS_PER_DAY);
    }
    for gone in outcome.deserted {
        emit(
            state,
            format!("{} 사기가 바닥나 부대를 떠났다.", attach(&gone.name, i_ga)),
            EventBody::UnitDeserted {
                unit_id: gone.id,
                name: gone.name,
            },
        );
    }
}

/// 스냅샷 `army.upkeep_preview`: 다음 정산에 필요한 급여·식량과 보유량. 부대가 비면 `None`.
pub(in crate::world) fn preview(state: &WorldState) -> Option<UpkeepPreview> {
    if state.army.used_slots() == 0 {
        return None;
    }
    let need = upkeep_need(&state.army);
    let (gold, food) = (state.character.gold, state.character.food);
    Some(UpkeepPreview {
        wage_total: need.wage,
        food_needed: need.food,
        gold,
        food,
        shortfall: UpkeepShortfall {
            wage: need.wage.saturating_sub(gold),
            food: need.food.saturating_sub(food),
        },
    })
}

/// 체불과 굶음이 겹치면 체불로 낸다 (변화량은 합산 값이다).
fn reason(cause: MoraleCause) -> MoraleReason {
    match cause {
        MoraleCause::Upkeep => MoraleReason::Upkeep,
        MoraleCause::Unpaid | MoraleCause::UnpaidAndStarved => MoraleReason::Unpaid,
        MoraleCause::Starved => MoraleReason::Starved,
    }
}

fn text_settled(wage: u32, food: u32) -> String {
    format!("부대 정산: 급여 {wage}, 식량 {food} 을 썼다.")
}

fn text_morale(name: &str, change: &MoraleChange, warn: bool) -> String {
    let base = if change.delta > 0 {
        format!("{} 올랐다.", attach_morale(name))
    } else {
        format!("{} 떨어졌다.", attach_morale(name))
    };
    if warn {
        format!("{base} 사기가 {MORALE_ABSENT_BELOW} 아래라 이탈이 걱정된다.")
    } else {
        base
    }
}

fn attach_morale(name: &str) -> String {
    format!("{}의 사기가", name)
}
