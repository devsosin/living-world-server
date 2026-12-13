//! 스냅샷 `world` 필드.

use serde::{Deserialize, Serialize};

use super::event::WorldEventSummary;
use super::faction::FactionView;
use super::territory::TerritoryView;

/// 세계 소식: 세력·영토·진행 중이거나 최근 끝난 사건.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorldView {
    pub factions: Vec<FactionView>,
    pub territories: Vec<TerritoryView>,
    pub events: Vec<WorldEventSummary>,
}
