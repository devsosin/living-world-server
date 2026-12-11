//! world-engine: 인증, 월드 액터, 전투 판정, 상태 변경, 구독

use tracing_subscriber::fmt;

#[tokio::main]
async fn main() {
    fmt::init();
    tracing::info!("world-engine 시작 (골격 단계: 아직 아무 작업도 하지 않습니다)");
}
