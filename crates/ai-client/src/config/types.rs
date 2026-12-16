//! 설정 타입과 환경변수 읽기.

use std::path::PathBuf;
use std::time::Duration;

use living_world_protocol::{AiLayer, AiMode};
use thiserror::Error;

/// AI 모드 환경변수 키: `off`(기본)·`mock`·`record`·`replay`·`live`.
pub const AI_MODE_KEY: &str = "AI_MODE";

/// 녹화 스냅샷 폴더 환경변수 키 (llmapi 규칙). `record`·`replay` 에 필요하다.
pub const REPLAY_DIR_KEY: &str = "LLM_REPLAY_DIR";

/// 계층별 공급자·모델 라우팅 파일(TOML) 경로 환경변수 키. `live`·`record` 에 필요하다. 키 값은 파일에 두지 않는다.
pub const LLM_CONFIG_KEY: &str = "AI_LLM_CONFIG";

/// 모델별 단가 파일(TOML/JSON) 경로 환경변수 키 (선택, D-118). 없으면 비용 없이 토큰만 센다.
pub const PRICE_TABLE_KEY: &str = "AI_PRICE_TABLE";

/// 월드별 24시간 토큰 예산 환경변수 키 (선택). 정수.
pub const AI_TOKEN_BUDGET_KEY: &str = "AI_TOKEN_BUDGET";

/// 공급자 키 환경변수 이름 (가칭, D-103). 값은 읽지 않고 있는지만 본다.
pub const PROVIDER_KEY_NAMES: [&str; 3] = ["OPENAI_API_KEY", "GOOGLE_API_KEY", "ANTHROPIC_API_KEY"];

/// 기본 토큰 예산 (24시간, 가설: 측정 전, open-questions 27번).
const DEFAULT_TOKEN_BUDGET: u64 = 200_000;

/// 계층별 예산 몫 (World : Chief : Individual = 10 : 20 : 70, 가설).
const BUDGET_SHARES: [(AiLayer, u64); 3] = [
    (AiLayer::World, 10),
    (AiLayer::Chief, 20),
    (AiLayer::Individual, 70),
];

/// 한 번의 연속 실패 상한과 차단 시간 (가설: 5회 / 5분).
const BREAKER_FAILURES: u32 = 5;
const BREAKER_OPEN: Duration = Duration::from_secs(300);

/// 호출 타임아웃 (가설: Chief·World 20초, NPC 8초).
const TIMEOUT_STRATEGIC: Duration = Duration::from_secs(20);
const TIMEOUT_INDIVIDUAL: Duration = Duration::from_secs(8);

/// 직전 호출과의 실시간 간격 하한 (가설: Chief 60초, World 300초, 개별은 없음 — D-108).
const INTERVAL_CHIEF: Duration = Duration::from_secs(60);
const INTERVAL_WORLD: Duration = Duration::from_secs(300);

/// 토큰 예산.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BudgetConfig {
    /// 월드별 24시간 총 토큰.
    pub total: u64,
}

impl BudgetConfig {
    /// 계층 몫의 토큰 상한.
    pub fn layer_limit(&self, layer: AiLayer) -> u64 {
        let share = BUDGET_SHARES
            .iter()
            .find(|(candidate, _)| *candidate == layer)
            .map_or(0, |(_, share)| *share);
        self.total / 100 * share + self.total % 100 * share / 100
    }
}

/// 서킷 차단기 설정.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreakerConfig {
    pub max_failures: u32,
    pub open_for: Duration,
}

/// AI 설정 전체.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AiConfig {
    /// 실제로 쓰는 모드 (`live`·`record` 인데 키가 없으면 `off`).
    pub mode: AiMode,
    /// 요청한 모드가 키 부족으로 내려갔다면 요청한 값 (로그·경고용).
    pub downgraded_from: Option<AiMode>,
    /// 녹화 스냅샷 폴더 (`replay`·`record`).
    pub replay_dir: Option<PathBuf>,
    /// 라우팅 파일 (`live`·`record`).
    pub llm_config: Option<PathBuf>,
    /// 단가 파일 (선택).
    pub price_table: Option<PathBuf>,
    pub budget: BudgetConfig,
    pub breaker: BreakerConfig,
}

impl AiConfig {
    /// 키 조회 함수에서 읽는다. 값이 틀리면 시작하지 않는다(`off` 로 몰래 바꾸지 않는다).
    /// `live`·`record` 인데 공급자 키가 하나도 없으면 시작을 막지 않고 `off` 로 내린다(호출한 쪽이 경고를 남긴다).
    ///
    /// # Errors
    /// 모드·예산 값이 올바르지 않을 때 `AiConfigError`.
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<AiConfig, AiConfigError> {
        let mut config = AiConfig::default();
        let requested = match lookup(AI_MODE_KEY).filter(|value| !value.trim().is_empty()) {
            None => AiMode::Off,
            Some(value) => parse_mode(&value)?,
        };
        if let Some(value) = lookup(AI_TOKEN_BUDGET_KEY).filter(|value| !value.trim().is_empty()) {
            config.budget.total = value
                .trim()
                .parse::<u64>()
                .map_err(|_| AiConfigError::InvalidBudget(value))?;
        }
        let present = |name: &str| lookup(name).filter(|value| !value.trim().is_empty());
        let has_key = PROVIDER_KEY_NAMES
            .iter()
            .any(|name| present(name).is_some());
        config.replay_dir = present(REPLAY_DIR_KEY).map(PathBuf::from);
        config.llm_config = present(LLM_CONFIG_KEY).map(PathBuf::from);
        config.price_table = present(PRICE_TABLE_KEY).map(PathBuf::from);
        if satisfied(requested, has_key, &config) {
            config.mode = requested;
        } else {
            config.mode = AiMode::Off;
            config.downgraded_from = Some(requested);
        }
        Ok(config)
    }

    /// 계층별 호출 타임아웃.
    pub fn timeout(&self, layer: AiLayer) -> Duration {
        match layer {
            AiLayer::World | AiLayer::Chief => TIMEOUT_STRATEGIC,
            AiLayer::Individual => TIMEOUT_INDIVIDUAL,
        }
    }

    /// 계층별 직전 호출과의 실시간 간격 하한 (D-108).
    pub fn min_interval(&self, layer: AiLayer) -> Duration {
        match layer {
            AiLayer::World => INTERVAL_WORLD,
            AiLayer::Chief => INTERVAL_CHIEF,
            AiLayer::Individual => Duration::ZERO,
        }
    }
}

impl Default for AiConfig {
    fn default() -> AiConfig {
        AiConfig {
            mode: AiMode::Off,
            downgraded_from: None,
            replay_dir: None,
            llm_config: None,
            price_table: None,
            budget: BudgetConfig {
                total: DEFAULT_TOKEN_BUDGET,
            },
            breaker: BreakerConfig {
                max_failures: BREAKER_FAILURES,
                open_for: BREAKER_OPEN,
            },
        }
    }
}

/// 모드에 필요한 것이 갖춰졌나: `live` 는 키와 라우팅 파일, `record` 는 거기에 녹화 폴더, `replay` 는 녹화 폴더만 있으면 된다.
fn satisfied(mode: AiMode, has_key: bool, config: &AiConfig) -> bool {
    match mode {
        AiMode::Off | AiMode::Mock => true,
        AiMode::Replay => config.replay_dir.is_some(),
        AiMode::Live => has_key && config.llm_config.is_some(),
        AiMode::Record => has_key && config.llm_config.is_some() && config.replay_dir.is_some(),
    }
}

fn parse_mode(value: &str) -> Result<AiMode, AiConfigError> {
    match value.trim().to_ascii_lowercase().as_str() {
        "off" => Ok(AiMode::Off),
        "mock" => Ok(AiMode::Mock),
        "record" => Ok(AiMode::Record),
        "replay" => Ok(AiMode::Replay),
        "live" => Ok(AiMode::Live),
        _ => Err(AiConfigError::InvalidMode(value.to_owned())),
    }
}

/// AI 설정 오류.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AiConfigError {
    #[error("환경변수 AI_MODE 값이 올바르지 않다: {0} (off|mock|record|replay|live)")]
    InvalidMode(String),
    #[error("환경변수 AI_TOKEN_BUDGET 값이 올바르지 않다: {0}")]
    InvalidBudget(String),
}
