//! scheduler-worker: 예약 작업 제출

use tracing_subscriber::fmt;

#[tokio::main]
async fn main() {
    fmt::init();
    tracing::info!("scheduler-worker 시작 (골격 단계: 아직 아무 작업도 하지 않습니다)");
}
