use super::*;
use crate::ids::{LocationId, RouteId};
use crate::map::MapPoint;

fn calendar(year: u64, day: u64, hour: u64, minute: u64, second: u64) -> CalendarTime {
    CalendarTime {
        year,
        day,
        hour,
        minute,
        second,
    }
}

#[test]
fn zero_is_first_moment_of_epoch_year() {
    assert_eq!(GameTime(0).to_calendar(), calendar(1, 1, 0, 0, 0));
}

#[test]
fn calendar_conversion_roundtrips_and_carries_over() {
    let time = GameTime::from_calendar(calendar(3, 12, 8, 40, 5)).unwrap();
    assert_eq!(time.to_calendar(), calendar(3, 12, 8, 40, 5));
    // 연말 마지막 초 + 1초 = 다음 해 1일 0시.
    let last = GameTime::from_calendar(calendar(3, 360, 23, 59, 59)).unwrap();
    assert_eq!(GameTime(last.0 + 1).to_calendar(), calendar(4, 1, 0, 0, 0));
}

#[test]
fn from_calendar_rejects_out_of_range_values() {
    assert_eq!(GameTime::from_calendar(calendar(0, 1, 0, 0, 0)), None);
    assert_eq!(GameTime::from_calendar(calendar(1, 0, 0, 0, 0)), None);
    assert_eq!(GameTime::from_calendar(calendar(1, 361, 0, 0, 0)), None);
    assert_eq!(GameTime::from_calendar(calendar(1, 1, 24, 0, 0)), None);
    assert_eq!(GameTime::from_calendar(calendar(1, 1, 0, 60, 0)), None);
    assert_eq!(GameTime::from_calendar(calendar(1, 1, 0, 0, 60)), None);
}

#[test]
fn display_uses_imperial_calendar_format() {
    let text = calendar(3, 12, 8, 40, 5).to_string();
    assert_eq!(text, "제국력 3년 12일차 08시 40분 05초");
}

#[test]
fn position_serializes_with_type_tag() {
    let at_node = Position::AtNode {
        location: LocationId::new("gate"),
    };
    let json = serde_json::to_string(&at_node).unwrap();
    assert_eq!(json, r#"{"type":"at_node","location":"gate"}"#);
    assert_eq!(serde_json::from_str::<Position>(&json).unwrap(), at_node);
}

#[test]
fn stopped_on_route_serializes_with_type_tag() {
    let stopped = Position::StoppedOnRoute {
        route: RouteId::new("ab"),
        from: LocationId::new("a"),
        to: LocationId::new("b"),
        traveled_seconds: 600,
    };
    let json = serde_json::to_string(&stopped).unwrap();
    assert_eq!(
        json,
        r#"{"type":"stopped_on_route","route":"ab","from":"a","to":"b","traveled_seconds":600}"#
    );
    assert_eq!(serde_json::from_str::<Position>(&json).unwrap(), stopped);
}

#[test]
fn point_positions_serialize_with_type_tag() {
    let at_point = Position::AtPoint {
        point: MapPoint { x: 36.0, y: 70.5 },
    };
    let json = serde_json::to_string(&at_point).unwrap();
    assert_eq!(json, r#"{"type":"at_point","point":{"x":36.0,"y":70.5}}"#);
    assert_eq!(serde_json::from_str::<Position>(&json).unwrap(), at_point);

    let on_path = Position::OnPath {
        departed_at: GameTime(1000),
        to: MapPoint { x: 1.0, y: 2.0 },
    };
    let json = serde_json::to_string(&on_path).unwrap();
    assert_eq!(
        json,
        r#"{"type":"on_path","departed_at":1000,"to":{"x":1.0,"y":2.0}}"#
    );
    assert_eq!(serde_json::from_str::<Position>(&json).unwrap(), on_path);
}
