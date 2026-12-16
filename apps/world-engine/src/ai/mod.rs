//! `GET /api/ai/status`: AI 모드·차단기·예산·계층별 계측, `GET /api/ai/usage`: 월간 사용량 요약 (읽기 전용, 운영·개발용).
//! `GET /api/ai/proposals`: 최근 `proposal_decided` 기록 (관리자용 읽기 전용, #329). 저장된 기록을 재시작 뒤에도 본다.
//! 월드 경로 밖이다. `status` 는 인증이 없고, `usage`·`proposals` 는 최소 가드(토큰 또는 루프백)가 있다. 키·공급자 이름은 상태 응답에 없다 (사용량 요약은 모델별 합계를 싣는다). 상태를 바꾸지 않는다.
//! 오늘·이번 달 사용량은 저장소(ai-worker 가 쌓는 일 집계)가 있으면 그 값이 우선이고, 없으면 이 프로세스의 계측이다.

use std::collections::BTreeMap;
use std::net::SocketAddr;

use axum::extract::{ConnectInfo, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::routing::get;
use axum::{Extension, Json, Router};
use living_world_ai_client::{day_of, month_of, month_range, now_unix_secs};
use living_world_protocol::{
    AiLayer, AiStatus, AiUsageRow, AiUsageSummary, ProposalDecided, UsageTotals,
};
use serde::{Deserialize, Serialize};

use crate::app::AppState;
use crate::world::DEV_WORLD_ID;

/// `GET /api/ai/proposals` 응답: 오래된 것부터.
#[derive(Debug, Serialize)]
pub struct ProposalsView {
    pub recent: Vec<ProposalDecided>,
}

#[derive(Debug, Deserialize)]
struct UsageQuery {
    /// `YYYY-MM` (UTC). 없으면 이번 달.
    month: Option<String>,
}

/// 경로 표 (`/api` 접두 아래에도 `app::router` 가 같은 경로를 둔다).
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/ai/status", get(status))
        .route("/ai/proposals", get(proposals))
        .route("/ai/usage", get(usage))
}

async fn status(State(app): State<AppState>) -> Result<Json<AiStatus>, StatusCode> {
    let mut status = app.ai().status();
    let today = day_of(now_unix_secs());
    let month = month_of(&today).to_owned();
    let (month_first, month_last) = month_range(&month);
    let rows = app
        .ai_usage()
        .ai_usage(DEV_WORLD_ID, &month_first, &month_last)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    for (layer, stats) in &mut status.by_layer {
        let mine = || rows.iter().filter(|row| row.layer == *layer);
        if mine().next().is_none() {
            continue;
        }
        stats.today = sum(mine().filter(|row| row.day == today));
        stats.month = sum(mine());
    }
    // ai-worker 가 보고한 차단기·예산·호출·지연을 합친다 (SRV-345, D-900). 읽지 못하면 엔진 값만 보인다.
    if let Ok(Some((at_ms, worker))) = app.ai_worker_status().ai_worker_status(DEV_WORLD_ID).await {
        status.merge_worker(&worker, at_ms, now_unix_secs().saturating_mul(1000));
    }
    Ok(Json(status))
}

async fn usage(
    State(app): State<AppState>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
    Query(query): Query<UsageQuery>,
) -> Result<Json<AiUsageSummary>, StatusCode> {
    admin_only(&app, &headers, peer)?;
    let month = query
        .month
        .unwrap_or_else(|| month_of(&day_of(now_unix_secs())).to_owned());
    if !valid_month(&month) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let (first, last) = month_range(&month);
    let rows = app
        .ai_usage()
        .ai_usage(DEV_WORLD_ID, &first, &last)
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(Json(summarize(&month, &rows)))
}

/// 달 전체를 (계층, 공급자, 모델, 모드)별로 합친다.
fn summarize(month: &str, rows: &[AiUsageRow]) -> AiUsageSummary {
    let mut by_layer: BTreeMap<AiLayer, UsageTotals> = AiLayer::ALL
        .into_iter()
        .map(|layer| (layer, UsageTotals::default()))
        .collect();
    let mut merged: BTreeMap<(AiLayer, String, String, String), UsageTotals> = BTreeMap::new();
    for row in rows {
        by_layer.entry(row.layer).or_default().add(&row.totals);
        merged
            .entry((
                row.layer,
                row.provider.clone(),
                row.model.clone(),
                row.mode.clone(),
            ))
            .or_default()
            .add(&row.totals);
    }
    AiUsageSummary {
        month: month.to_owned(),
        by_layer,
        rows: merged
            .into_iter()
            .map(|((layer, provider, model, mode), totals)| AiUsageRow {
                day: month.to_owned(),
                layer,
                provider,
                model,
                mode,
                totals,
            })
            .collect(),
    }
}

fn sum<'a>(rows: impl Iterator<Item = &'a AiUsageRow>) -> UsageTotals {
    let mut total = UsageTotals::default();
    for row in rows {
        total.add(&row.totals);
    }
    total
}

fn valid_month(month: &str) -> bool {
    let bytes = month.as_bytes();
    bytes.len() == 7
        && bytes[4] == b'-'
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && matches!(
            &month[5..],
            "01" | "02" | "03" | "04" | "05" | "06" | "07" | "08" | "09" | "10" | "11" | "12"
        )
}

/// 관리자 읽기 경로 보호 (최소 가드, 전체 관리자 인증은 PHASE 4 #313): 토큰을 정했으면 Bearer 토큰이 맞아야 하고,
/// 정하지 않았으면 루프백 접속만 허용한다 (접속 주소를 알 수 없으면 거부).
fn admin_only(
    app: &AppState,
    headers: &HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<(), StatusCode> {
    match app.admin_token() {
        Some(token) => {
            let given = headers
                .get(header::AUTHORIZATION)
                .and_then(|value| value.to_str().ok())
                .and_then(|value| value.strip_prefix("Bearer "));
            if given.is_some_and(|given| same_secret(given, token)) {
                Ok(())
            } else {
                Err(StatusCode::UNAUTHORIZED)
            }
        }
        None => match peer {
            Some(Extension(ConnectInfo(addr))) if addr.ip().is_loopback() => Ok(()),
            _ => Err(StatusCode::FORBIDDEN),
        },
    }
}

/// 길이가 같으면 모든 바이트를 비교해 시간 차로 값을 짐작하지 못하게 한다.
fn same_secret(given: &str, expected: &str) -> bool {
    given.len() == expected.len()
        && given
            .bytes()
            .zip(expected.bytes())
            .fold(0u8, |diff, (a, b)| diff | (a ^ b))
            == 0
}

async fn proposals(
    State(app): State<AppState>,
    headers: HeaderMap,
    peer: Option<Extension<ConnectInfo<SocketAddr>>>,
) -> Result<Json<ProposalsView>, StatusCode> {
    admin_only(&app, &headers, peer)?;
    let store = app.world(DEV_WORLD_ID).map_err(|_| StatusCode::NOT_FOUND)?;
    let recent = store
        .run(|state| state.proposals.recent().cloned().collect())
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(Json(ProposalsView { recent }))
}

#[cfg(test)]
mod tests;
