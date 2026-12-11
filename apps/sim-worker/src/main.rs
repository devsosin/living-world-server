//! sim-worker: 대규모 전투, 지역 시뮬레이션

use tracing_subscriber::fmt;

#[tokio::main]
async fn main() {
    fmt::init();
    tracing::info!("sim-worker 시작 (골격 단계: 아직 아무 작업도 하지 않습니다)");
}
