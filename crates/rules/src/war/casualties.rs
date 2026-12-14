//! 손실 분배와 사기 갱신.

use super::constants::{
    MORALE_BASE_LOSS, MORALE_LOSING_SIDE_LOSS, MORALE_LOSS_PER_LOSS_PERCENT, MORALE_MAX,
    MORALE_WINNER_RECOVERY, ROUT_MORALE, UNSUPPLIED_MORALE_LOSS,
};
use super::types::WarSide;

/// 이번 단계 전력 비교에서 이 편의 처지.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Edge {
    Ahead,
    Even,
    Behind,
}

/// 한 분대의 이번 단계 손실 (보고용).
#[derive(Debug, Clone, Copy)]
pub(super) struct SquadLoss {
    pub lost: u32,
}

/// `damage` 만큼의 병력을 싸울 수 있는 분대에 병력 비례로 나눠 잃게 한다. 잃은 병력과 분대별 기록을 돌려준다.
pub(super) fn apply_damage(side: &mut WarSide, damage: u64) -> (u32, Vec<SquadLoss>) {
    let total = u64::from(side.active_troops());
    let damage = damage.min(total);
    let mut share: Vec<u64> = side
        .squads
        .iter()
        .map(|squad| {
            if squad.is_active() && total > 0 {
                damage * u64::from(squad.troops) / total
            } else {
                0
            }
        })
        .collect();
    // 나눗셈에서 남은 병력은 앞 분대부터 하나씩 더 잃는다.
    let mut left = damage - share.iter().sum::<u64>();
    for (squad, share) in side.squads.iter().zip(share.iter_mut()) {
        if left == 0 {
            break;
        }
        if squad.is_active() && *share < u64::from(squad.troops) {
            *share += 1;
            left -= 1;
        }
    }
    let mut lost_total = 0;
    let mut losses = Vec::with_capacity(side.squads.len());
    for (squad, share) in side.squads.iter_mut().zip(share) {
        let lost = u32::try_from(share).unwrap_or(u32::MAX).min(squad.troops);
        squad.troops -= lost;
        lost_total += lost;
        losses.push(SquadLoss { lost });
    }
    side.losses += lost_total;
    (lost_total, losses)
}

/// 단계가 끝난 뒤 사기를 갱신하고 무너진 분대를 전열에서 뺀다.
/// `before` 는 손실 전 분대별 병력(`apply_damage` 호출 전 값).
pub(super) fn update_morale(side: &mut WarSide, before: &[u32], losses: &[SquadLoss], edge: Edge) {
    for ((squad, &troops_before), loss) in side.squads.iter_mut().zip(before).zip(losses) {
        if !squad.is_active() {
            continue;
        }
        let percent = (loss.lost * 100).checked_div(troops_before).unwrap_or(0);
        let mut drop = MORALE_BASE_LOSS + percent * MORALE_LOSS_PER_LOSS_PERCENT;
        if !squad.supplied {
            drop += UNSUPPLIED_MORALE_LOSS;
        }
        if edge == Edge::Behind {
            drop += MORALE_LOSING_SIDE_LOSS;
        }
        let mut morale = squad.morale.saturating_sub(drop);
        if edge == Edge::Ahead {
            morale = (morale + MORALE_WINNER_RECOVERY).min(MORALE_MAX);
        }
        squad.morale = morale;
        if squad.troops > 0 && morale <= ROUT_MORALE {
            squad.routed = true;
        }
    }
}
