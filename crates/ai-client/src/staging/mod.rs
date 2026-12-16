//! 사건 연출 서술 (SRV-71, design/16 "사실과 서술을 분리한다"): 서버가 확정한 사건의 템플릿 문장을 사실로 주고, AI 는
//! 같은 사실을 다른 말로 풀어 쓴 문장만 돌려준다. 새 수치·사건을 만들면 검증에서 버려지고 템플릿 서술이 그대로 남는다.

mod request;

pub use request::{
    MAX_STAGING_CHARS, PROMPT_STAGING, StagingBrief, check_staging, parse_staging, staging_request,
};

#[cfg(test)]
mod tests;
