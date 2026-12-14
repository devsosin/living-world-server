//! 가방: 칸 수 제한과 묶음 상한 (D-026 A).

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::constants::DEFAULT_BAG_CAPACITY;
use super::types::{Item, ItemStack};
use crate::ids::ItemId;

/// 가방 변경 거절 사유. 거절되면 가방은 바뀌지 않는다.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum InventoryError {
    /// 빈 칸이 모자라 다 넣을 수 없다 (`BAG_FULL`).
    #[error("가방에 빈 칸이 없다")]
    Full,
    /// 가진 수량이 모자라거나 없다 (`ITEM_NOT_FOUND`).
    #[error("가방에 그 아이템이 부족하다: {0:?}")]
    NotEnough(ItemId),
}

/// 캐릭터가 가진 아이템 목록. 한 칸 = 한 묶음이고 `stacks.len()` 이 `capacity` 를 넘지 않는다.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    pub stacks: Vec<ItemStack>,
    /// 칸 수. 옛 저장본에는 없어 기본값(24)으로 읽고, 기본값이면 쓰지 않는다.
    #[serde(
        default = "default_capacity",
        skip_serializing_if = "is_default_capacity"
    )]
    pub capacity: u32,
}

impl Inventory {
    /// 해당 아이템의 보유 수량.
    pub fn count(&self, item: &ItemId) -> u32 {
        self.stacks
            .iter()
            .filter(|stack| &stack.item == item)
            .map(|stack| stack.count)
            .sum()
    }

    /// 쓰는 칸 수.
    pub fn used_slots(&self) -> usize {
        self.stacks.len()
    }

    /// 이 정의의 아이템을 지금 몇 개까지 더 넣을 수 있는가 (기존 묶음의 빈 자리 + 빈 칸).
    pub fn room_for(&self, def: &Item) -> u32 {
        let cap = def.kind.stack_cap();
        let in_stacks: u32 = self
            .stacks
            .iter()
            .filter(|stack| stack.item == def.id)
            .map(|stack| cap.saturating_sub(stack.count))
            .sum();
        let free_slots = (self.capacity as usize).saturating_sub(self.stacks.len());
        in_stacks.saturating_add(cap.saturating_mul(u32::try_from(free_slots).unwrap_or(u32::MAX)))
    }

    /// 상한을 지켜 넣는다. 다 넣을 수 없으면 아무것도 넣지 않고 `Full`.
    ///
    /// # Errors
    /// 빈 칸이 모자라면 `InventoryError::Full`.
    pub fn try_add(&mut self, def: &Item, count: u32) -> Result<(), InventoryError> {
        if count > self.room_for(def) {
            return Err(InventoryError::Full);
        }
        let cap = def.kind.stack_cap();
        let mut remaining = count;
        for stack in self.stacks.iter_mut().filter(|s| s.item == def.id) {
            let put = remaining.min(cap.saturating_sub(stack.count));
            stack.count += put;
            remaining -= put;
        }
        while remaining > 0 {
            let put = remaining.min(cap);
            self.stacks.push(ItemStack {
                item: def.id.clone(),
                count: put,
            });
            remaining -= put;
        }
        Ok(())
    }

    /// 꺼낸다. 모자라면 아무것도 빼지 않고 `NotEnough`. 뒤쪽 묶음부터 비운다.
    ///
    /// # Errors
    /// 보유 수량이 `count` 보다 적으면 `InventoryError::NotEnough`.
    pub fn remove(&mut self, item: &ItemId, count: u32) -> Result<(), InventoryError> {
        if count == 0 || self.count(item) < count {
            return Err(InventoryError::NotEnough(item.clone()));
        }
        let mut remaining = count;
        for stack in self.stacks.iter_mut().rev().filter(|s| &s.item == item) {
            let take = remaining.min(stack.count);
            stack.count -= take;
            remaining -= take;
            if remaining == 0 {
                break;
            }
        }
        self.stacks.retain(|stack| stack.count > 0);
        Ok(())
    }

    /// 상한 없이 넣는다. 한 종류는 한 묶음으로 합친다. 가방 제한이 필요 없는 곳
    /// (옛 보상 정산, 테스트 준비)용이고 새 코드는 [`Inventory::try_add`] 를 쓴다.
    pub fn add(&mut self, item: ItemId, count: u32) {
        match self.stacks.iter_mut().find(|stack| stack.item == item) {
            Some(stack) => stack.count += count,
            None => self.stacks.push(ItemStack { item, count }),
        }
    }
}

impl Default for Inventory {
    fn default() -> Inventory {
        Inventory {
            stacks: Vec::new(),
            capacity: DEFAULT_BAG_CAPACITY,
        }
    }
}

fn default_capacity() -> u32 {
    DEFAULT_BAG_CAPACITY
}

fn is_default_capacity(capacity: &u32) -> bool {
    *capacity == DEFAULT_BAG_CAPACITY
}
