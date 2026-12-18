//! 설정 타입과 환경변수 읽기.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::str::FromStr;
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

/// 호출을 허용할 계층 환경변수 키 (선택): `world,chief,npc` 중 쉼표로 고른다. 없으면 모두. 고르지 않은 계층은 호출 없이 템플릿으로 간다.
pub const AI_TIERS_KEY: &str = "AI_TIERS";

/// 프로세스당 실호출 비용 상한(USD) 환경변수 키 (선택, 예: `0.30`). 이 프로세스가 쓴 비용이 닿으면 더 부르지 않고 템플릿으로 간다.
pub const AI_BUDGET_USD_KEY: &str = "AI_BUDGET_USD";

/// 공급자 키 환경변수 이름 (가칭, D-103). 값은 읽지 않고 있는지만 본다.
pub const PROVIDER_KEY_NAMES: [&str; 2] = ["OPENAI_API_KEY", "ANTHROPIC_API_KEY"];

/// 공급자 이름과 그 키 환경변수 이름 (`PROVIDER_KEY_NAMES` 와 같은 순서). 상태 보고용.
pub const PROVIDERS: [(&str, &str); 2] = [
    ("openai", "OPENAI_API_KEY"),
    ("anthropic", "ANTHROPIC_API_KEY"),
];

/// 등급별 공급자 환경변수 (`LLM_<등급>_PROVIDER`, D-171). 라우팅 파일 없이 환경변수만으로 등급을 정할 때 쓴다.
pub const TIER_PROVIDER_KEYS: [&str; 3] = [
    "LLM_WORLD_PROVIDER",
    "LLM_CHIEF_PROVIDER",
    "LLM_NPC_PROVIDER",
];

/// 등급별 기본 라우팅 (소유자 결정 2026-12-18): 주 = Anthropic, 폴백 = OpenAI. Gemini 는 쓰지 않는다.
/// 라우팅 파일이 없고 그 등급의 `LLM_<등급>_PROVIDER`·`_MODEL` 환경변수도 없을 때만 쓴다.
pub const DEFAULT_TIER_ROUTING: [TierRouting; 3] = [
    TierRouting {
        tier: "WORLD",
        provider: "anthropic",
        model: "claude-opus-5-5",
        thinking_mode: "level",
        fallback_provider: "openai",
        fallback_model: "gpt-6.3-astra",
    },
    TierRouting {
        tier: "CHIEF",
        provider: "anthropic",
        model: "claude-opus-5-5",
        thinking_mode: "level",
        fallback_provider: "openai",
        fallback_model: "gpt-6.2-sol",
    },
    TierRouting {
        tier: "NPC",
        provider: "anthropic",
        model: "claude-haiku-5-5",
        thinking_mode: "level",
        fallback_provider: "openai",
        fallback_model: "gpt-6-luna",
    },
];

/// 기본 토큰 예산 (24시간, 가설: 측정 전, open-questions 27번).
const DEFAULT_TOKEN_BUDGET: u64 = 200_000;

/// 한도 환경변수 키 (모두 선택, 없으면 아래 기본값). 값은 가설이며 소유자가 검토한다 (docs#55).
/// 계층별 예산 몫 `세계,수장,개별` (쉼표, 합이 100 이 아니어도 각 몫은 백분율로 쓴다).
pub const AI_BUDGET_SHARES_KEY: &str = "AI_BUDGET_SHARES";
/// 연속 실패 상한 (회).
pub const AI_BREAKER_FAILURES_KEY: &str = "AI_BREAKER_FAILURES";
/// 차단 시간 (초).
pub const AI_BREAKER_OPEN_SECS_KEY: &str = "AI_BREAKER_OPEN_SECS";
/// Chief·World 호출 타임아웃 (초).
pub const AI_TIMEOUT_STRATEGIC_SECS_KEY: &str = "AI_TIMEOUT_STRATEGIC_SECS";
/// NPC(Individual) 호출 타임아웃 (초).
pub const AI_TIMEOUT_INDIVIDUAL_SECS_KEY: &str = "AI_TIMEOUT_INDIVIDUAL_SECS";
/// Chief 호출 간격 하한 (초).
pub const AI_INTERVAL_CHIEF_SECS_KEY: &str = "AI_INTERVAL_CHIEF_SECS";
/// World 호출 간격 하한 (초).
pub const AI_INTERVAL_WORLD_SECS_KEY: &str = "AI_INTERVAL_WORLD_SECS";
/// 키가 거부(401/403)된 공급자를 건너뛰는 시간 (초). 지나면 한 번 다시 시도한다.
pub const AI_AUTH_COOLDOWN_SECS_KEY: &str = "AI_AUTH_COOLDOWN_SECS";
/// 동시에 진행하는 호출 상한 (프로세스당).
pub const AI_MAX_CONCURRENT_KEY: &str = "AI_MAX_CONCURRENT";

/// 계층별 예산 몫 기본값 (World : Chief : Individual = 10 : 20 : 70, 가설).
const DEFAULT_SHARES: [u64; 3] = [10, 20, 70];

/// 한 번의 연속 실패 상한과 차단 시간 기본값 (가설: 5회 / 5분).
const BREAKER_FAILURES: u32 = 5;
const BREAKER_OPEN_SECS: u64 = 300;

/// 호출 타임아웃 기본값 (가설: Chief·World 20초, NPC 8초).
const TIMEOUT_STRATEGIC_SECS: u64 = 20;
const TIMEOUT_INDIVIDUAL_SECS: u64 = 8;

/// 직전 호출과의 실시간 간격 하한 기본값 (가설: Chief 60초, World 300초, 개별은 없음 — D-108).
const INTERVAL_CHIEF_SECS: u64 = 60;
const INTERVAL_WORLD_SECS: u64 = 300;

/// 거부된 공급자 건너뛰기 기본값 (가설: 10분).
const AUTH_COOLDOWN_SECS: u64 = 600;

/// 동시 호출 상한 기본값 (가설: 4).
const MAX_CONCURRENT: usize = 4;

/// 등급 하나의 기본 라우팅: 주 공급자·모델과 폴백 공급자·모델.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TierRouting {
    /// 등급 이름 (`WORLD`·`CHIEF`·`NPC`, 환경변수 이름의 가운데).
    pub tier: &'static str,
    pub provider: &'static str,
    pub model: &'static str,
    pub thinking_mode: &'static str,
    /// 주 공급자 키가 없거나 거부(401/403)될 때 쓰는 공급자·모델 (`LLM_<등급>_FALLBACK_*`).
    pub fallback_provider: &'static str,
    pub fallback_model: &'static str,
}

/// 토큰 예산.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BudgetConfig {
    /// 월드별 24시간 총 토큰.
    pub total: u64,
    /// 계층 몫(백분율) `[World, Chief, Individual]`.
    pub shares: [u64; 3],
}

impl BudgetConfig {
    /// 계층 몫의 토큰 상한.
    pub fn layer_limit(&self, layer: AiLayer) -> u64 {
        let share = match layer {
            AiLayer::World => self.shares[0],
            AiLayer::Chief => self.shares[1],
            AiLayer::Individual => self.shares[2],
        };
        self.total / 100 * share + self.total % 100 * share / 100
    }
}

/// 서킷 차단기 설정.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreakerConfig {
    pub max_failures: u32,
    pub open_for: Duration,
}

/// 호출 타임아웃과 주기 하한.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LimitConfig {
    pub timeout_strategic: Duration,
    pub timeout_individual: Duration,
    pub interval_chief: Duration,
    pub interval_world: Duration,
    /// 동시에 진행하는 호출 상한.
    pub max_concurrent: usize,
    /// 키가 거부된 공급자를 건너뛰는 시간.
    pub auth_cooldown: Duration,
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
    /// 라우팅 파일 없이 `LLM_<등급>_PROVIDER`·`_MODEL` 환경변수로 등급을 정했는가.
    pub env_routing: bool,
    /// 단가 파일 (선택).
    pub price_table: Option<PathBuf>,
    pub budget: BudgetConfig,
    /// 호출을 허용한 계층 (`AI_TIERS`, 기본 모두). 나머지는 `Fallback::Disabled` 로 템플릿에 남는다.
    pub tiers: BTreeSet<AiLayer>,
    /// 프로세스당 실호출 비용 상한, micro-USD (`AI_BUDGET_USD`, 기본 없음). 단가 파일이 없으면 비용을 못 세므로 상한도 듣지 않는다.
    pub spend_cap_micro_usd: Option<u64>,
    pub breaker: BreakerConfig,
    pub limits: LimitConfig,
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
        read_limits(&lookup, &mut config)?;
        if let Some(value) = lookup(AI_TIERS_KEY).filter(|value| !value.trim().is_empty()) {
            config.tiers = parse_tiers(&value)?;
        }
        if let Some(value) = lookup(AI_BUDGET_USD_KEY).filter(|value| !value.trim().is_empty()) {
            config.spend_cap_micro_usd = Some(parse_usd_micro(&value)?);
        }
        let present = |name: &str| lookup(name).filter(|value| !value.trim().is_empty());
        let has_key = PROVIDER_KEY_NAMES
            .iter()
            .any(|name| present(name).is_some());
        config.replay_dir = present(REPLAY_DIR_KEY).map(PathBuf::from);
        config.llm_config = present(LLM_CONFIG_KEY).map(PathBuf::from);
        config.price_table = present(PRICE_TABLE_KEY).map(PathBuf::from);
        config.env_routing = TIER_PROVIDER_KEYS
            .iter()
            .any(|name| present(name).is_some());
        if satisfied(requested, has_key, &config) {
            config.mode = requested;
        } else {
            config.mode = AiMode::Off;
            config.downgraded_from = Some(requested);
        }
        Ok(config)
    }

    /// 이 계층의 호출을 허용했는가 (`AI_TIERS`).
    pub fn tier_enabled(&self, layer: AiLayer) -> bool {
        self.tiers.contains(&layer)
    }

    /// 계층별 호출 타임아웃.
    pub fn timeout(&self, layer: AiLayer) -> Duration {
        match layer {
            AiLayer::World | AiLayer::Chief => self.limits.timeout_strategic,
            AiLayer::Individual => self.limits.timeout_individual,
        }
    }

    /// 계층별 직전 호출과의 실시간 간격 하한 (D-108).
    pub fn min_interval(&self, layer: AiLayer) -> Duration {
        match layer {
            AiLayer::World => self.limits.interval_world,
            AiLayer::Chief => self.limits.interval_chief,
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
            env_routing: false,
            price_table: None,
            budget: BudgetConfig {
                total: DEFAULT_TOKEN_BUDGET,
                shares: DEFAULT_SHARES,
            },
            tiers: AiLayer::ALL.into_iter().collect(),
            spend_cap_micro_usd: None,
            breaker: BreakerConfig {
                max_failures: BREAKER_FAILURES,
                open_for: Duration::from_secs(BREAKER_OPEN_SECS),
            },
            limits: LimitConfig {
                timeout_strategic: Duration::from_secs(TIMEOUT_STRATEGIC_SECS),
                timeout_individual: Duration::from_secs(TIMEOUT_INDIVIDUAL_SECS),
                interval_chief: Duration::from_secs(INTERVAL_CHIEF_SECS),
                interval_world: Duration::from_secs(INTERVAL_WORLD_SECS),
                max_concurrent: MAX_CONCURRENT,
                auth_cooldown: Duration::from_secs(AUTH_COOLDOWN_SECS),
            },
        }
    }
}

/// 모드에 필요한 것이 갖춰졌나: `live` 는 키(라우팅은 파일 → 환경변수 → 기본값), `record` 는 거기에 녹화 폴더, `replay` 는 녹화 폴더만 있으면 된다.
fn satisfied(mode: AiMode, has_key: bool, config: &AiConfig) -> bool {
    match mode {
        AiMode::Off | AiMode::Mock => true,
        AiMode::Replay => config.replay_dir.is_some(),
        AiMode::Live => has_key,
        AiMode::Record => has_key && config.replay_dir.is_some(),
    }
}

fn read_limits(
    lookup: &impl Fn(&str) -> Option<String>,
    config: &mut AiConfig,
) -> Result<(), AiConfigError> {
    let secs = |key: &'static str, into: &mut Duration| -> Result<(), AiConfigError> {
        if let Some(value) = number::<u64>(lookup, key)? {
            *into = Duration::from_secs(value);
        }
        Ok(())
    };
    secs(AI_BREAKER_OPEN_SECS_KEY, &mut config.breaker.open_for)?;
    secs(
        AI_TIMEOUT_STRATEGIC_SECS_KEY,
        &mut config.limits.timeout_strategic,
    )?;
    secs(
        AI_TIMEOUT_INDIVIDUAL_SECS_KEY,
        &mut config.limits.timeout_individual,
    )?;
    secs(
        AI_INTERVAL_CHIEF_SECS_KEY,
        &mut config.limits.interval_chief,
    )?;
    secs(
        AI_INTERVAL_WORLD_SECS_KEY,
        &mut config.limits.interval_world,
    )?;
    secs(AI_AUTH_COOLDOWN_SECS_KEY, &mut config.limits.auth_cooldown)?;
    if let Some(value) = number(lookup, AI_BREAKER_FAILURES_KEY)? {
        config.breaker.max_failures = value;
    }
    if let Some(value) = number::<usize>(lookup, AI_MAX_CONCURRENT_KEY)? {
        if value == 0 {
            return Err(AiConfigError::InvalidLimit(
                AI_MAX_CONCURRENT_KEY,
                "0".into(),
            ));
        }
        config.limits.max_concurrent = value;
    }
    if let Some(value) = lookup(AI_BUDGET_SHARES_KEY).filter(|value| !value.trim().is_empty()) {
        config.budget.shares =
            parse_shares(&value).ok_or(AiConfigError::InvalidLimit(AI_BUDGET_SHARES_KEY, value))?;
    }
    Ok(())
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

/// `npc,chief` → 계층 집합. 이름은 `world`·`chief`·`npc`(= `individual`), 대소문자 무시.
fn parse_tiers(value: &str) -> Result<BTreeSet<AiLayer>, AiConfigError> {
    value
        .split(',')
        .map(|part| match part.trim().to_ascii_lowercase().as_str() {
            "world" => Ok(AiLayer::World),
            "chief" => Ok(AiLayer::Chief),
            "npc" | "individual" => Ok(AiLayer::Individual),
            _ => Err(AiConfigError::InvalidLimit(AI_TIERS_KEY, value.to_owned())),
        })
        .collect()
}

/// `0.30` → `300000` (micro-USD). 소수점 아래 6자리까지, 부동소수점 없이 읽는다.
fn parse_usd_micro(value: &str) -> Result<u64, AiConfigError> {
    let invalid = || AiConfigError::InvalidLimit(AI_BUDGET_USD_KEY, value.to_owned());
    let trimmed = value.trim();
    let (whole, frac) = trimmed.split_once('.').unwrap_or((trimmed, ""));
    if frac.len() > 6 || !frac.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(invalid());
    }
    let whole: u64 = whole.parse().map_err(|_| invalid())?;
    let frac: u64 = format!("{frac:0<6}").parse().map_err(|_| invalid())?;
    whole
        .checked_mul(1_000_000)
        .and_then(|micro| micro.checked_add(frac))
        .ok_or_else(invalid)
}

fn number<T: FromStr>(
    lookup: &impl Fn(&str) -> Option<String>,
    key: &'static str,
) -> Result<Option<T>, AiConfigError> {
    match lookup(key).filter(|value| !value.trim().is_empty()) {
        None => Ok(None),
        Some(value) => value
            .trim()
            .parse::<T>()
            .map(Some)
            .map_err(|_| AiConfigError::InvalidLimit(key, value)),
    }
}

/// `10,20,70` → `[10, 20, 70]`. 세 개가 아니거나 100 을 넘는 몫이 있으면 `None`.
fn parse_shares(value: &str) -> Option<[u64; 3]> {
    let parts: Vec<u64> = value
        .split(',')
        .map(|part| part.trim().parse::<u64>().ok())
        .collect::<Option<_>>()?;
    let shares: [u64; 3] = parts.try_into().ok()?;
    shares.iter().all(|share| *share <= 100).then_some(shares)
}

/// AI 설정 오류.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AiConfigError {
    #[error("환경변수 AI_MODE 값이 올바르지 않다: {0} (off|mock|record|replay|live)")]
    InvalidMode(String),
    #[error("환경변수 AI_TOKEN_BUDGET 값이 올바르지 않다: {0}")]
    InvalidBudget(String),
    #[error("환경변수 {0} 값이 올바르지 않다: {1}")]
    InvalidLimit(&'static str, String),
}

/// 공급자별 키가 환경에 있는지 (`공급자 이름 → 있음`). 값은 읽지 않고 있는지만 본다.
pub fn provider_key_report(lookup: impl Fn(&str) -> Option<String>) -> BTreeMap<String, bool> {
    PROVIDERS
        .iter()
        .map(|(provider, name)| {
            let present = lookup(name).is_some_and(|value| !value.trim().is_empty());
            ((*provider).to_owned(), present)
        })
        .collect()
}
