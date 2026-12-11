//! ai-worker: AI 호출, 서술/전략 생성

use tracing_subscriber::fmt;

#[tokio::main]
async fn main() {
    fmt::init();
    tracing::info!("ai-worker 시작 (골격 단계: 아직 아무 작업도 하지 않습니다)");
}
