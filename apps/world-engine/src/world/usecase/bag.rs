//! 가방·장비 행동 (design/20): `equip_item`·`unequip_item`·`use_item`·`discard_item`·`claim_loot`.
//! 상태 변경은 이벤트 하나가 확정하므로 이동 변경 경로(`Change`)를 거치지 않는다 (`contribute` 와 같다).
//! 최대치가 바뀌는 행동은 먼저 회복분을 확정한다 (장비 변경이 공짜 회복이 되지 않게).

use living_world_domain::character::ProficiencyBonus;
use living_world_domain::ids::ItemId;
use living_world_domain::item::Item;
use living_world_protocol::EquipSlot;
use living_world_protocol::{
    ActionAccepted, ActionId, ActionJobId, ActionRequest, ErrorCode, EventBody, ItemSource,
    StateChangeCause,
};
use living_world_rules::item::{ItemCommandError, Situation, discard, equip, unequip, use_item};
use living_world_rules::loot::{ClaimError, claim};
use living_world_rules::skill::proficiency_bonus;

use super::change::Rejection;
use super::emit::emit;
use super::{effective, loot, narration, recovery, view};
use crate::clock::ClockReading;
use crate::world::types::WorldState;

/// 이 모듈이 처리하는 행동인가.
pub(super) fn handles(action: ActionId) -> bool {
    matches!(
        action,
        ActionId::EquipItem
            | ActionId::UnequipItem
            | ActionId::UseItem
            | ActionId::DiscardItem
            | ActionId::ClaimLoot
    )
}

/// 행동 하나를 확정하고 응답을 만든다. 거절이면 상태는 그대로다.
pub(super) fn apply(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<ActionAccepted, Rejection> {
    match request.action_id {
        ActionId::EquipItem => equip_item(state, now, request),
        ActionId::UnequipItem => unequip_item(state, now, request),
        ActionId::UseItem => use_consumable(state, now, request),
        ActionId::DiscardItem => discard_item(state, now, request),
        _ => claim_loot(state, now, request),
    }?;
    state.last_job += 1;
    Ok(ActionAccepted {
        action_job_id: ActionJobId(format!("job_{}", state.last_job)),
        game_start_seconds: None,
        game_end_seconds: None,
        real_duration_seconds: 0,
        state_version: state.state_version,
        available_actions: view::available_ids(state, now.game_time),
    })
}

fn equip_item(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<(), Rejection> {
    let item = target(request)?;
    recovery::commit(state, now.game_time);
    // 무기를 끼우면 그 계열, 아니면 지금 든 무기 계열의 숙련 보정으로 최대치를 다시 계산한다.
    let is_weapon = state
        .catalog
        .items
        .iter()
        .any(|def| def.id == item && def.weapon_type.is_some());
    let held = if is_weapon {
        Some(item.clone())
    } else {
        state.character.equipment.weapon.clone()
    };
    let bonus = bonus_after(state, held.as_ref());
    let outcome = equip(
        &state.character,
        &state.catalog.items,
        &item,
        request.slot.map(Into::into),
        Situation::Free,
        bonus,
    )
    .map_err(|error| item_rejection(&error))?;
    state.character = outcome.character;
    let name = loot::item_name(state, &item);
    emit(
        state,
        narration::equipped(&name),
        EventBody::EquipmentChanged {
            slot: outcome.slot.into(),
            from: outcome.from,
            to: outcome.to,
        },
    );
    Ok(())
}

fn unequip_item(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<(), Rejection> {
    let slot = request
        .slot
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "slot(벗을 칸)이 필요하다"))?;
    recovery::commit(state, now.game_time);
    let held = if slot == EquipSlot::Weapon {
        None
    } else {
        state.character.equipment.weapon.clone()
    };
    let bonus = bonus_after(state, held.as_ref());
    let outcome = unequip(
        &state.character,
        &state.catalog.items,
        slot.into(),
        Situation::Free,
        bonus,
    )
    .map_err(|error| item_rejection(&error))?;
    let name = outcome
        .from
        .as_ref()
        .map_or_else(String::new, |id| loot::item_name(state, id));
    state.character = outcome.character;
    emit(
        state,
        narration::unequipped(&name),
        EventBody::EquipmentChanged {
            slot: outcome.slot.into(),
            from: outcome.from,
            to: outcome.to,
        },
    );
    Ok(())
}

fn use_consumable(
    state: &mut WorldState,
    now: ClockReading,
    request: &ActionRequest,
) -> Result<(), Rejection> {
    let item = target(request)?;
    recovery::commit(state, now.game_time);
    let outcome = use_item(
        &state.character,
        &state.catalog.items,
        &item,
        Situation::Free,
        effective::stats(state),
    )
    .map_err(|error| item_rejection(&error))?;
    state.character = outcome.character;
    let mut effects = Vec::new();
    if outcome.hp > 0 {
        effects.push(format!("HP +{}", outcome.hp));
    }
    if outcome.mp > 0 {
        effects.push(format!("MP +{}", outcome.mp));
    }
    if outcome.food > 0 {
        effects.push(format!("식량 +{}", outcome.food));
    }
    let name = loot::item_name(state, &item);
    emit(
        state,
        narration::item_used(&name, &effects),
        EventBody::ItemUsed {
            item,
            hp: (outcome.hp > 0).then_some(outcome.hp),
            mp: (outcome.mp > 0).then_some(outcome.mp),
            food: (outcome.food > 0).then_some(outcome.food),
        },
    );
    Ok(())
}

fn discard_item(
    state: &mut WorldState,
    _now: ClockReading,
    request: &ActionRequest,
) -> Result<(), Rejection> {
    let item = target(request)?;
    let count = request.count.unwrap_or(1);
    state.character = discard(&state.character, &item, count, Situation::Free)
        .map_err(|error| item_rejection(&error))?;
    let name = loot::item_name(state, &item);
    emit(
        state,
        narration::item_discarded(&name, count),
        // 버리기는 전용 이벤트가 없다: 가방 변화는 스냅샷이 말하고 서술만 남긴다.
        EventBody::StateChanged {
            cause: StateChangeCause::ItemDiscarded {
                item: item.clone(),
                count,
            },
        },
    );
    Ok(())
}

fn claim_loot(
    state: &mut WorldState,
    _now: ClockReading,
    request: &ActionRequest,
) -> Result<(), Rejection> {
    let item = target(request)?;
    let outcome = claim(
        &mut state.character.inventory,
        &mut state.pending_loot,
        &state.catalog.items,
        &item,
    )
    .map_err(|error| match error {
        ClaimError::NotPending(_) => Rejection::new(ErrorCode::ItemNotFound, error.to_string()),
        ClaimError::BagFull => Rejection::new(ErrorCode::BagFull, error.to_string()),
    })?;
    let rarity = loot::item_rarity(state, &item);
    let name = loot::item_name(state, &item);
    emit(
        state,
        narration::loot_claimed(&name, outcome.claimed),
        EventBody::ItemGained {
            item,
            count: outcome.claimed,
            source: ItemSource::Claim,
            rarity,
        },
    );
    Ok(())
}

fn target(request: &ActionRequest) -> Result<ItemId, Rejection> {
    request
        .target_id
        .as_deref()
        .map(ItemId::new)
        .ok_or_else(|| Rejection::new(ErrorCode::InvalidAction, "target_id(아이템 ID)가 필요하다"))
}

/// 규칙 거절 → 계약 오류 코드 (design/15).
fn item_rejection(error: &ItemCommandError) -> Rejection {
    let code = match error {
        ItemCommandError::UnknownItem(_) | ItemCommandError::NotInBag(_) => ErrorCode::ItemNotFound,
        ItemCommandError::LevelTooLow { .. } => ErrorCode::LevelTooLow,
        ItemCommandError::SlotMismatch { .. } => ErrorCode::SlotMismatch,
        ItemCommandError::BagFull => ErrorCode::BagFull,
        ItemCommandError::InBattle
        | ItemCommandError::NotEquipment(_)
        | ItemCommandError::NotUsable(_)
        | ItemCommandError::NoEffect(_)
        | ItemCommandError::NothingEquipped(_) => ErrorCode::InvalidAction,
    };
    Rejection::new(code, error.to_string())
}

/// 변경 뒤에 손에 들고 있을 무기 계열의 숙련 보정 (무기를 끼우면 그 무기, 무기를 벗으면 없음, 그 밖에는 지금 무기).
fn bonus_after(state: &WorldState, held: Option<&ItemId>) -> ProficiencyBonus {
    let weapon_type = held
        .and_then(|id| state.catalog.items.iter().find(|def| &def.id == id))
        .and_then(|def| def.weapon_type);
    proficiency_bonus(&state.character, weapon_type)
}

/// 지금 요청할 수 있는 가방·장비 행동 (후보 순서). 전투 중이 아님은 호출자가 이미 거른다.
pub(super) fn available(state: &WorldState) -> Vec<ActionId> {
    let character = &state.character;
    let items = &state.catalog.items;
    let bag_has = |test: &dyn Fn(&Item) -> bool| {
        character
            .inventory
            .stacks
            .iter()
            .filter_map(|stack| items.iter().find(|def| def.id == stack.item))
            .any(test)
    };
    let mut ids = Vec::new();
    if bag_has(&|def| def.slot.is_some()) {
        ids.push(ActionId::EquipItem);
    }
    if !character.equipment.is_empty() {
        ids.push(ActionId::UnequipItem);
    }
    if bag_has(&|def| def.usable()) {
        ids.push(ActionId::UseItem);
    }
    if !character.inventory.stacks.is_empty() {
        ids.push(ActionId::DiscardItem);
    }
    if !state.pending_loot.is_empty() {
        ids.push(ActionId::ClaimLoot);
    }
    ids
}
