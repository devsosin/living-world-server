//! scheduler-worker: 예약 작업 제출

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    tracing::info!("scheduler-worker 시작 (골격 단계: 아직 아무 작업도 하지 않습니다)");
}
