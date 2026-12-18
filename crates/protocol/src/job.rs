//! 프로세스 간 작업 계약.

use living_world_domain::EntityId;
use serde::{Deserialize, Serialize};

use crate::ai::{ProposalEnvelope, StagingProposal};
use crate::quest::QuestOfferProposal;

/// 작업을 식별하는 ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct JobId(pub u64);

/// 작업이 다루는 대상 개체 참조.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobTarget {
    pub job: JobId,
    pub entity: EntityId,
}

/// 워커가 world-engine 에 제출하는 내부 명령 (D-105 A: `storage` 의 명령 큐로 전한다, HTTP 내부 API 는 없다).
/// 큐 행에는 `kind`(문자열)와 `payload`(JSON)로 저장되고, world-engine 이 이 타입으로 읽어 검증·한 번만 커밋한다.
/// 모르는 `kind` 는 엔진이 `failed` 로 끝낸다(상태를 바꾸지 않는다).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Command {
    /// 만기가 된 예약 작업을 처리하라 (scheduler-worker). 처리할 것이 없으면 아무 일도 하지 않는다.
    SettleDue,
    /// AI 제안 한 건을 검증하라 (ai-worker, SRV-67). 확정은 계층별 이슈(Chief SRV-68, World SRV-69)가 연결한다.
    Proposal(ProposalEnvelope),
    /// 이벤트에 AI 연출 서술을 입히라 (ai-worker, SRV-71). 검증을 통과해야 반영되고, 아니면 템플릿 서술이 남는다.
    Staging(StagingProposal),
    /// NPC 가 제안할 의뢰 템플릿과 문구를 정하라 (ai-worker, SRV-178). 엔진이 허용 템플릿·문구를 검증한 뒤 힌트로만 쓴다.
    QuestOffer(QuestOfferProposal),
    /// AI 제안 한 건을 검토 큐에 올려라 (SRV-179). 관리자가 승인하기 전에는 검증도 적용도 하지 않는다.
    ReviewProposal(ProposalEnvelope),
}

impl Command {
    /// 큐 행의 `kind` 열 값.
    pub fn kind(&self) -> &'static str {
        match self {
            Command::SettleDue => "settle_due",
            Command::Proposal(_) => "proposal",
            Command::Staging(_) => "staging",
            Command::QuestOffer(_) => "quest_offer",
            Command::ReviewProposal(_) => "review_proposal",
        }
    }
}

/// 명령 처리 결과 (큐의 결과 열).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum CommandOutcome {
    Done,
    /// 처리하지 않았다 (모르는 종류·검증 실패 등). 상태는 바뀌지 않았다.
    Failed {
        reason: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_target_roundtrips_through_json() {
        let t = JobTarget {
            job: JobId(1),
            entity: EntityId(2),
        };
        let json = serde_json::to_string(&t).unwrap();
        assert_eq!(serde_json::from_str::<JobTarget>(&json).unwrap(), t);
    }

    #[test]
    fn command_wire_shape_is_kind_and_payload() {
        let value = serde_json::to_value(Command::SettleDue).unwrap();
        assert_eq!(value, serde_json::json!({ "kind": "settle_due" }));
        assert_eq!(
            serde_json::from_value::<Command>(value).unwrap(),
            Command::SettleDue
        );
        assert_eq!(Command::SettleDue.kind(), "settle_due");
    }

    #[test]
    fn unknown_command_kind_does_not_parse() {
        let raw = serde_json::json!({ "kind": "launch_missiles", "payload": {} });
        assert!(serde_json::from_value::<Command>(raw).is_err());
    }

    #[test]
    fn outcome_roundtrips() {
        for outcome in [
            CommandOutcome::Done,
            CommandOutcome::Failed { reason: "x".into() },
        ] {
            let json = serde_json::to_string(&outcome).unwrap();
            assert_eq!(
                serde_json::from_str::<CommandOutcome>(&json).unwrap(),
                outcome
            );
        }
    }
}
