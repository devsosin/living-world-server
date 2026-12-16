//! 평가한 AI 제안의 장부: 본 제안 ID(멱등)와 서버 전용 `proposal_decided` 기록. 월드 상태 문서에 함께 저장해 재시작 뒤에도
//! 같은 ID 를 다시 평가하지 않고 기록이 남는다 (#329, D-108).

use std::collections::VecDeque;

use living_world_ai_client::SeenProposals;
use living_world_protocol::ProposalDecided;
use serde::{Deserialize, Serialize};

/// 메모리에 두는 최근 기록 수.
const LOG_LIMIT: usize = 200;

/// 제안 장부.
#[derive(Debug, Default)]
pub struct ProposalLedger {
    pub seen: SeenProposals,
    log: VecDeque<ProposalDecided>,
}

impl ProposalLedger {
    pub fn new() -> ProposalLedger {
        ProposalLedger::default()
    }

    /// 결정을 기록한다 (오래된 것부터 밀려난다).
    pub fn push(&mut self, record: ProposalDecided) {
        if self.log.len() == LOG_LIMIT {
            self.log.pop_front();
        }
        self.log.push_back(record);
    }

    /// 최근 결정 (오래된 것부터).
    pub fn recent(&self) -> impl Iterator<Item = &ProposalDecided> {
        self.log.iter()
    }

    /// 저장용 문서.
    pub fn to_doc(&self) -> ProposalLedgerDoc {
        ProposalLedgerDoc {
            seen: self.seen.ids(),
            log: self.log.iter().cloned().collect(),
        }
    }

    /// 저장해 둔 문서로 되살린다.
    pub fn from_doc(doc: ProposalLedgerDoc) -> ProposalLedger {
        let skip = doc.log.len().saturating_sub(LOG_LIMIT);
        ProposalLedger {
            seen: SeenProposals::from_ids(doc.seen),
            log: doc.log.into_iter().skip(skip).collect(),
        }
    }
}

/// 저장하는 장부 문서. 옛 저장본에는 없다 (빈 장부).
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProposalLedgerDoc {
    pub seen: Vec<String>,
    pub log: Vec<ProposalDecided>,
}
