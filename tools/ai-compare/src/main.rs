//! 같은 사례(월드 입력 요약)를 모델 목록에 차례로 보내 스키마·서버 검증 통과, 지연, 토큰, 비용을 잰다.
//!
//! 사용: `ai-compare <결과.jsonl> <등급=공급자:모델[:thinking모드]>...` (등급: world|chief|npc).
//! 키는 `OPENAI_API_KEY`·`GOOGLE_API_KEY`·`ANTHROPIC_API_KEY` 환경변수로만 읽고 어디에도 쓰지 않는다.
//! 단가는 `AI_PRICE_TABLE` 파일(없으면 비용 0 으로 센다). 응답 원문은 결과 파일에 들어가므로 키는 없다.

mod cases;

use std::collections::HashMap;
use std::env::{args, var};
use std::fs::File;
use std::io::Write;
use std::process::exit;
use std::time::{Duration, Instant};

use living_world_ai_client::LlmRequest;
use llmapi::{LlmClient, PriceTable, Router, RouterConfig};
use serde_json::{Value, json};

use cases::{Case, all_cases};

/// 호출 하나의 제한 시간 (초).
const TIMEOUT_SECS: u64 = 120;

#[tokio::main]
async fn main() {
    let args: Vec<String> = args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("사용: ai-compare <결과.jsonl> <등급=공급자:모델[:모드]>...");
        exit(2);
    }
    let prices = var("AI_PRICE_TABLE")
        .ok()
        .and_then(|path| PriceTable::from_file(path).ok())
        .unwrap_or_default();
    let mut out = File::create(&args[0]).expect("결과 파일을 만들 수 없다");
    let cases = all_cases();
    for spec in &args[1..] {
        let Some((tier, target)) = spec.split_once('=') else {
            eprintln!("형식 오류: {spec}");
            continue;
        };
        let mut parts = target.splitn(3, ':');
        let (provider, model) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        let mode = parts.next().unwrap_or("level");
        let router = match build_router(tier, provider, model, mode) {
            Ok(router) => router,
            Err(error) => {
                eprintln!("{spec}: 라우터 실패: {error}");
                continue;
            }
        };
        for case in cases.iter().filter(|case| case.tier == tier) {
            let line = run(&router, case, provider, model, &prices).await;
            writeln!(out, "{line}").expect("쓰기 실패");
            eprintln!(
                "{tier} {provider}:{model} {} -> ok={} schema={} server={} {}ms",
                case.name,
                line["call_ok"],
                line["schema_valid"],
                line["server_valid"],
                line["latency_ms"]
            );
        }
    }
}

/// 한 등급을 지정한 공급자·모델로 라우팅한 라우터 (키는 환경변수 조회로만 읽는다).
fn build_router(tier: &str, provider: &str, model: &str, mode: &str) -> Result<Router, String> {
    let upper = tier.to_uppercase();
    let overrides: HashMap<String, String> = HashMap::from([
        (format!("LLM_{upper}_PROVIDER"), provider.to_owned()),
        (format!("LLM_{upper}_MODEL"), model.to_owned()),
        (format!("LLM_{upper}_THINKING_MODE"), mode.to_owned()),
    ]);
    let lookup = |key: &str| overrides.get(key).cloned().or_else(|| var(key).ok());
    let mut config = RouterConfig::default();
    config.apply_env(lookup).map_err(|e| e.to_string())?;
    Router::from_config(config, lookup).map_err(|e| e.to_string())
}

async fn run(
    router: &Router,
    case: &Case,
    provider: &str,
    model: &str,
    prices: &PriceTable,
) -> Value {
    let request: LlmRequest = case
        .request
        .clone()
        .timeout(Duration::from_secs(TIMEOUT_SECS));
    let started = Instant::now();
    let result = router.complete(request).await;
    let wall_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    match result {
        Err(error) => json!({
            "tier": case.tier, "case": case.name, "provider": provider, "model": model,
            "call_ok": false, "error": error.to_string(), "latency_ms": wall_ms,
            "schema_valid": false, "server_valid": false,
        }),
        Ok(response) => {
            let verdict = (case.check)(&response.text);
            let cost = prices
                .models
                .get(model)
                .map(|price| price.cost_micro_usd(&response.usage));
            json!({
                "tier": case.tier, "case": case.name, "provider": provider, "model": model,
                "call_ok": true, "latency_ms": wall_ms,
                "input_tokens": response.usage.input_tokens,
                "output_tokens": response.usage.output_tokens,
                "reasoning_tokens": response.usage.reasoning_tokens,
                "cost_micro_usd": cost,
                "finish": format!("{:?}", response.finish_reason),
                "schema_valid": verdict.schema_valid,
                "server_valid": verdict.server_valid,
                "reject": verdict.reason,
                "text": response.text,
            })
        }
    }
}
