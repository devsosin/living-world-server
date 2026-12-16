//! scheduler-worker 실행 파일: 설정 읽기, 로깅, 실행, 종료 신호 처리만 한다.

use std::process::ExitCode;

use scheduler_worker::{Config, run};
use tracing_subscriber::fmt;

#[tokio::main]
async fn main() -> ExitCode {
    fmt::init();
    let config = match Config::from_env() {
        Ok(config) => config,
        Err(error) => {
            tracing::error!(%error, "설정 오류");
            return ExitCode::FAILURE;
        }
    };
    match run(config).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!(%error, "scheduler-worker 종료");
            ExitCode::FAILURE
        }
    }
}
