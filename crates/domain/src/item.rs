//! 아이템 종류와 인벤토리. 포획 도구는 없다 (테이밍, DOC-1).

use serde::{Deserialize, Serialize};

use crate::ids::ItemId;

/// 아이템의 성격.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    /// 사용하면 소모되는 아이템.
    Consumable,
    /// 전리품·재료.
    Material,
}

/// 아이템 종류 정의.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub id: ItemId,
    pub name: String,
    pub kind: ItemKind,
}

/// 같은 종류 아이템 묶음.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemStack {
    pub item: ItemId,
    pub count: u32,
}

/// 캐릭터가 가진 아이템 목록.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Inventory {
    pub stacks: Vec<ItemStack>,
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

    /// 아이템을 넣는다. 같은 종류는 한 묶음으로 합친다.
    pub fn add(&mut self, item: ItemId, count: u32) {
        match self.stacks.iter_mut().find(|stack| stack.item == item) {
            Some(stack) => stack.count += count,
            None => self.stacks.push(ItemStack { item, count }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_merges_stacks_of_the_same_item() {
        let mut inventory = Inventory::default();
        inventory.add(ItemId::new("herb"), 2);
        inventory.add(ItemId::new("herb"), 3);
        inventory.add(ItemId::new("pelt"), 1);
        assert_eq!(inventory.stacks.len(), 2);
        assert_eq!(inventory.count(&ItemId::new("herb")), 5);
        assert_eq!(inventory.count(&ItemId::new("missing")), 0);
    }
}
