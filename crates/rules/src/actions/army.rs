//! 부대 후보: 보류 중인 포획 개체의 편입·방생·교체와 부대 유닛 방생.

use super::types::{ActionContext, ActionOption, ArmyOption};

/// 순서: 보류 개체마다 (자리가 있으면 편입, 가득 차면 부대 유닛별 교체), 보류 개체 방생,
/// 마지막으로 부대 유닛별 방생. 보류가 없고 부대도 비어 있으면 비어 있다.
/// 가득 찬 부대에 편입 후보는 나오지 않는다 (`SQUAD_FULL` 을 미리 막는다).
pub(super) fn army_options(ctx: &ActionContext<'_>) -> Vec<ActionOption> {
    let has_room = ctx.army.used_slots() < ctx.army.capacity();
    let mut options = Vec::new();
    for held in ctx.pending.units() {
        if has_room {
            options.push(ArmyOption::EnlistPending { unit: held.id });
        } else {
            options.extend(ctx.army.units().iter().map(|member| ArmyOption::Replace {
                pending: held.id,
                release: member.id,
            }));
        }
        options.push(ArmyOption::ReleasePending { unit: held.id });
    }
    options.extend(
        ctx.army
            .units()
            .iter()
            .map(|member| ArmyOption::ReleaseUnit { unit: member.id }),
    );
    options.into_iter().map(ActionOption::Army).collect()
}
