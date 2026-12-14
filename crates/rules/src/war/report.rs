//! 단계 보고: 프로토콜 `war_report` 의 바탕. 문장(템플릿)은 엔진이 만든다.

use living_world_domain::ids::FactionId;
use serde::{Deserialize, Serialize};

use super::types::{WarOutcome, WarSide, WarState};

/// 전쟁 진행 상태.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WarStatus {
    Ongoing,
    Ended,
}

/// 한 편의 단계 후 병력 상태.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SideReport {
    pub faction: FactionId,
    /// 싸울 수 있는 병력.
    pub troops: u32,
    /// 병력 가중 평균 사기 0~100.
    pub morale: u32,
    /// 누적 손실.
    pub losses: u32,
    /// 이번 단계에 잃은 병력.
    pub lost_this_phase: u32,
    /// 무너져 빠진 병력 (누적).
    pub routed: u32,
}

/// 분대별 이번 단계 결과.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SquadReport {
    pub id: u32,
    pub lost: u32,
    pub morale: u32,
    pub routed: bool,
}

/// 한 단계의 보고.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WarReport {
    /// 해결한 단계 번호 (1 부터).
    pub phase: u32,
    /// 공격측, 방어측 순서.
    pub sides: [SideReport; 2],
    /// 분대별 결과 (공격측 분대 뒤에 방어측 분대).
    pub squads: Vec<SquadReport>,
    /// 전선 위치 (천분율 0~1000).
    pub front: i64,
    pub status: WarStatus,
    /// `status` 가 `Ended` 일 때만.
    pub outcome: Option<WarOutcome>,
}

impl WarReport {
    pub(super) fn build(state: &WarState, lost: [u32; 2], squads: Vec<SquadReport>) -> WarReport {
        WarReport {
            phase: state.phase,
            sides: [
                side_report(&state.attacker, lost[0]),
                side_report(&state.defender, lost[1]),
            ],
            squads,
            front: state.front,
            status: if state.is_over() {
                WarStatus::Ended
            } else {
                WarStatus::Ongoing
            },
            outcome: state.outcome,
        }
    }
}

fn side_report(side: &WarSide, lost: u32) -> SideReport {
    SideReport {
        faction: side.faction.clone(),
        troops: side.active_troops(),
        morale: side.morale(),
        losses: side.losses,
        lost_this_phase: lost,
        routed: side.routed_troops(),
    }
}

/// 분대별 보고 항목.
pub(super) fn squad_reports(
    side: &WarSide,
    lost: &[super::casualties::SquadLoss],
) -> Vec<SquadReport> {
    side.squads
        .iter()
        .zip(lost)
        .map(|(squad, loss)| SquadReport {
            id: squad.id,
            lost: loss.lost,
            morale: squad.morale,
            routed: squad.routed,
        })
        .collect()
}
