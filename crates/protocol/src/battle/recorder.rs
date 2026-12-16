//! 틱마다 컴팩트 델타를 메모리에 쌓는다. 틱 경로에서는 바뀐 유닛만 훑는 비교와 복제 한 번뿐이고,
//! 직렬화·압축·저장은 전투가 끝난 뒤에 한다 (design/31 "쓰기 시점").

use super::delta::{BattleDelta, UnitSlots};
use super::frame::BattleFrame;
use super::message::BattleSnapshot;
use super::replay::{BattleReplay, REPLAY_KEYFRAME_INTERVAL};

/// 전투 하나의 기록기.
#[derive(Debug)]
pub struct Recorder {
    replay: BattleReplay,
    slots: UnitSlots,
    previous: BattleFrame,
}

impl Recorder {
    /// 시작 스냅샷(틱 0)에서 시작한다.
    pub fn new(snapshot: &BattleSnapshot) -> Recorder {
        let slots = UnitSlots::new(snapshot.start.units.iter().map(|unit| unit.id));
        let replay = BattleReplay {
            start: snapshot.start.clone(),
            keyframes: vec![keyframe(&snapshot.frame, &slots)],
            deltas: Vec::new(),
        };
        Recorder {
            replay,
            slots,
            previous: snapshot.frame.clone(),
        }
    }

    /// 한 틱의 프레임을 쌓는다 (행동 후보는 기록하지 않는다).
    pub fn push(&mut self, frame: &BattleFrame) {
        let delta = BattleDelta::between(Some(&self.previous), frame, &self.slots);
        self.replay.deltas.push(delta);
        if frame.tick.is_multiple_of(REPLAY_KEYFRAME_INTERVAL) {
            self.replay.keyframes.push(keyframe(frame, &self.slots));
        }
        self.previous = BattleFrame {
            available_actions: Vec::new(),
            ..frame.clone()
        };
    }

    /// 틱을 마친 기록.
    pub fn finish(self) -> BattleReplay {
        self.replay
    }
}

/// 전 유닛 상태를 담은 델타 (이벤트는 비운다: 델타 열이 이미 갖고 있다).
fn keyframe(frame: &BattleFrame, slots: &UnitSlots) -> BattleDelta {
    BattleDelta {
        events: Vec::new(),
        ..BattleDelta::between(None, frame, slots)
    }
}
