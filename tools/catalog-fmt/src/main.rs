//! 시드 정규화 도구. `catalog-fmt` 는 시드를 정규형으로 다시 쓰고, `catalog-fmt --check` 는 어긋난 파일을 알린다.
//! 저장소 루트에서 돌린다 (`scripts/verify.sh` 가 `--check` 를 부른다).

use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use living_world_domain::world::{canonical_seed, catalog_tables, parse_seed};

const SEED_DIR: &str = "catalog/seed";

fn main() -> ExitCode {
    let check = env::args().any(|arg| arg == "--check");
    match run(check) {
        Ok(0) => ExitCode::SUCCESS,
        Ok(count) => {
            eprintln!(
                "catalog-fmt: 정규형이 아닌 시드 {count}개 — `cargo run -p catalog-fmt` 로 고친다"
            );
            ExitCode::FAILURE
        }
        Err(message) => {
            eprintln!("catalog-fmt: {message}");
            ExitCode::FAILURE
        }
    }
}

/// 어긋난 파일 수를 돌려준다 (쓰기 모드에서는 고친 뒤 0).
fn run(check: bool) -> Result<usize, String> {
    let mut mismatched = 0;
    for table in catalog_tables() {
        let path = Path::new(SEED_DIR).join(format!("{}.json", table.name));
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let rows = parse_seed(table, &text).map_err(|e| format!("{}: {e}", path.display()))?;
        let canonical = canonical_seed(table, &rows);
        if canonical == text {
            continue;
        }
        if check {
            eprintln!("catalog-fmt: {} 가 정규형이 아니다", path.display());
            mismatched += 1;
        } else {
            fs::write(&path, canonical).map_err(|e| format!("{}: {e}", path.display()))?;
            println!("catalog-fmt: {} 를 다시 썼다", path.display());
        }
    }
    Ok(mismatched)
}
