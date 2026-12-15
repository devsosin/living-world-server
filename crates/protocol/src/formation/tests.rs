use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;

use super::{FormationRequest, FormationView};
use crate::action::{ActionId, ActionRequest};

const ACTION_SET: &str = include_str!("../../fixtures/formation/action_set_formation.json");
const ACTION_CLEAR: &str = include_str!("../../fixtures/formation/action_set_formation_clear.json");
const VIEW: &str = include_str!("../../fixtures/formation/formation_view.json");
const VIEW_EMPTY: &str = include_str!("../../fixtures/formation/formation_view_empty.json");

fn roundtrip<T>(raw: &str) -> T
where
    T: Serialize + DeserializeOwned,
{
    let value: serde_json::Value = serde_json::from_str(raw).unwrap();
    let parsed: T = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(serde_json::to_value(&parsed).unwrap(), value);
    parsed
}

#[test]
fn set_formation_action_roundtrips() {
    let request: ActionRequest = roundtrip(ACTION_SET);
    assert_eq!(request.action_id, ActionId::SetFormation);
    let cells = request.formation.expect("formation").cells;
    assert_eq!(cells.len(), 3);
    assert_eq!((cells[0].unit_id.0, cells[0].col, cells[0].row), (1, 1, 1));
}

#[test]
fn clear_formation_is_an_empty_cell_list() {
    let request: ActionRequest = roundtrip(ACTION_CLEAR);
    assert_eq!(request.formation, Some(FormationRequest::default()));
}

#[test]
fn view_exposes_grid_and_allowed_cells() {
    let view: FormationView = roundtrip(VIEW);
    assert_eq!((view.grid.cols, view.grid.rows, view.grid.cell), (12, 8, 4));
    assert_eq!(view.grid.allowed.len(), 24);
    assert_eq!(view.cells.len(), 3);
    let empty: FormationView = roundtrip(VIEW_EMPTY);
    assert!(empty.cells.is_empty());
}

#[test]
fn non_formation_actions_omit_the_field() {
    let request: ActionRequest = serde_json::from_value(json!({
        "action_id": "rest", "expected_state_version": 1, "idempotency_key": "k"
    }))
    .unwrap();
    assert!(request.formation.is_none());
}
