//! 평가한 AI 제안의 장부: 본 제안 ID(멱등)와 서버 전용 `proposal_decided` 기록. 저장하지 않는다.

use std::collections::VecDeque;

use living_world_ai_client::SeenProposals;
use living_world_protocol::ProposalDecided;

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
}
