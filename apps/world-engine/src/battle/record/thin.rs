//! 상한을 넘는 기록 줄이기 (design/31): 키프레임과 이벤트·재사용 대기·HP·상태는 두고, **위치만 바뀐** 유닛 항목을
//! `stride` 틱 간격으로 솎는다. 솎은 위치는 다음 간격 틱의 델타에 최신 값으로 실려 가므로 클라이언트가 같은 방식으로
//! 적용하면 된다 (이동이 최대 `stride - 1` 틱 늦게 보일 뿐이고, 보간은 클라이언트가 한다). 형식은 그대로다.

use std::collections::{BTreeSet, HashMap};
use std::mem::take;

use living_world_protocol::{BattleDelta, BattleReplay, DeltaUnit};

/// 솎는 간격 후보 (틱). 앞에서부터 시도하고 그래도 넘으면 저장하지 않는다.
pub const THIN_STRIDES: [u32; 3] = [2, 4, 8];

/// 위치만 바뀐 항목을 `stride` 의 배수 틱(과 마지막 틱)에만 싣는 사본.
pub fn thin_positions(replay: &BattleReplay, stride: u32) -> BattleReplay {
    let mut actual: HashMap<u32, DeltaUnit> = HashMap::new();
    let mut emitted: HashMap<u32, DeltaUnit> = HashMap::new();
    if let Some(first) = replay.keyframes.first() {
        for unit in &first.units {
            actual.insert(unit.0, *unit);
            emitted.insert(unit.0, *unit);
        }
    }
    let last_tick = replay.deltas.last().map_or(0, |delta| delta.tick);
    // 아직 내보내지 않은 위치 변화가 있는 슬롯.
    let mut pending: BTreeSet<u32> = BTreeSet::new();
    let deltas = replay
        .deltas
        .iter()
        .map(|delta| {
            for unit in &delta.units {
                actual.insert(unit.0, *unit);
            }
            let keep_all = delta.tick % stride == 0 || delta.tick == last_tick;
            let mut units = Vec::new();
            for unit in &delta.units {
                let position_only = emitted
                    .get(&unit.0)
                    .is_some_and(|sent| (sent.3, sent.4, sent.5) == (unit.3, unit.4, unit.5));
                if keep_all || !position_only {
                    pending.remove(&unit.0);
                    emitted.insert(unit.0, *unit);
                    units.push(*unit);
                } else {
                    pending.insert(unit.0);
                }
            }
            if keep_all {
                for slot in take(&mut pending) {
                    if let Some(unit) = actual.get(&slot)
                        && emitted.get(&slot) != Some(unit)
                    {
                        emitted.insert(slot, *unit);
                        units.push(*unit);
                    }
                }
                units.sort_by_key(|unit| unit.0);
                units.dedup_by_key(|unit| unit.0);
            }
            BattleDelta {
                units,
                ..delta.clone()
            }
        })
        .collect();
    BattleReplay {
        deltas,
        ..replay.clone()
    }
}
