//! 관리자 CLI: 저장된 전투 기록을 seed_log 로 다시 돌려 저장본과 비트 단위로 비교한다 (D-095 C, SRV-326).
//! 사용: `DATABASE_URL=... verify-battle [--world <id>] <battle_id>...`
//! DB 에 직접 붙는 서버 안쪽 도구라 HTTP 로 노출하지 않는다 (seed_log 는 API 에 없다).
//! 종료 코드: 0 = 모두 같거나 규칙 버전이 달라 건너뜀, 1 = 다른 기록·읽기 오류·없는 기록이 있음, 2 = 사용법 오류.
//! 키·접속 URL 값은 출력하지 않는다.

use std::env;
use std::process::ExitCode;

use living_world_storage::PgStorage;
use world_engine::battle::{Verdict, verify_stored};
use world_engine::world::DEV_WORLD_ID;

const USAGE: &str = "사용법: DATABASE_URL=... verify-battle [--world <id>] <battle_id>...";

#[derive(Debug, Default)]
struct Tally {
    identical: u32,
    diverged: u32,
    skipped: u32,
    missing: u32,
    errors: u32,
}

#[tokio::main]
async fn main() -> ExitCode {
    let mut world_id = DEV_WORLD_ID.to_owned();
    let mut ids = Vec::new();
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--world" {
            let Some(value) = args.next() else {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            };
            world_id = value;
        } else if let Ok(id) = arg.parse::<u64>() {
            ids.push(id);
        } else {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    }
    let Some(url) = env::var("DATABASE_URL").ok().filter(|url| !url.is_empty()) else {
        eprintln!("환경변수 DATABASE_URL 이 필요하다");
        return ExitCode::from(2);
    };
    if ids.is_empty() {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    let storage = match PgStorage::connect(&url).await {
        Ok(storage) => storage,
        Err(error) => {
            eprintln!("DB 에 연결하지 못했다: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut tally = Tally::default();
    for id in ids {
        match verify_stored(&storage, &world_id, id).await {
            Ok(Some(Verdict::Identical)) => {
                tally.identical += 1;
                println!("{id}: 같음");
            }
            Ok(Some(Verdict::Diverged)) => {
                tally.diverged += 1;
                println!("{id}: 다름 (같은 규칙 버전인데 결과가 달라졌다)");
            }
            Ok(Some(Verdict::RuleVersionChanged { recorded, current })) => {
                tally.skipped += 1;
                println!("{id}: 버전이 달라 건너뜀 (기록 {recorded}, 현재 {current})");
            }
            Ok(None) => {
                tally.missing += 1;
                println!("{id}: 기록이 없다");
            }
            Err(error) => {
                tally.errors += 1;
                println!("{id}: 오류 ({error})");
            }
        }
    }
    println!(
        "같음 {}, 다름 {}, 버전 달라 건너뜀 {}, 없음 {}, 오류 {}",
        tally.identical, tally.diverged, tally.skipped, tally.missing, tally.errors
    );
    if tally.diverged + tally.missing + tally.errors > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
