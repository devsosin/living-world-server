# Living World 서버

AI 텍스트 RPG "살아 있는 세계"의 Rust 서버 저장소입니다. 지속되는 공유 월드를 서버가 권위 있게 관리하고, AI 호출과 무거운 계산은 별도 워커 프로세스로 분리합니다. 현재는 구조만 갖춘 골격 단계이며 게임 로직은 아직 없습니다. 설계는 `../docs/plan/world_ai_rpg_plan_v0.4.html` 의 9장을 따릅니다.

## 구성

### crates (공용 라이브러리)

| crate | 역할 | 의존 |
| --- | --- | --- |
| `domain` | 개체, 월드 상태, 이벤트 타입 | - |
| `rules` | 전투, 포획, 이동, 확률 계산. 순수 규칙이며 I/O 를 하지 않습니다 | domain |
| `protocol` | Command / Job / Result / Event 타입 | domain |
| `storage` | 저장소 포트와 PostgreSQL(SQLx) 어댑터: 이벤트 로그, 스냅샷, 예약 작업 | domain, protocol |
| `ai-client` | LLM API 어댑터와 응답 스키마 (HTTP 코드는 아직 없습니다) | domain (protocol 예정) |

패키지 이름은 `living-world-<crate>` 입니다. 앱 bin 은 아직 공용 crate 에 의존하지 않으며, 실제로 쓰는 시점에 의존성을 추가합니다. 의존 방향은 `rules` → `domain`, `protocol` → `domain`, `storage`·`ai-client` → `domain` + `protocol`, apps → 필요한 crate 입니다.

### apps (실행 파일)

| bin | 역할 |
| --- | --- |
| `world-engine` | 설계 문서의 "Rust World Engine" 입니다. 인증, 월드 액터, 전투 판정, 상태 변경, 구독(API·WebSocket)을 맡으며 권위 있는 상태 변경은 이 bin 만 수행합니다 |
| `ai-worker` | AI 호출, 서술·전략 생성 |
| `sim-worker` | 대규모 전투, 지역 시뮬레이션 |
| `scheduler-worker` | 만료된 예약 이벤트를 명령으로 제출 |

각 bin 은 같은 workspace 에서 독립적으로 빌드하고 배포합니다.

나머지 워커(`ai-worker`, `sim-worker`, `scheduler-worker`)는 계산·제안만 하고 결과를 `world-engine` 에 제출합니다. `world-engine` 이 결과를 검증해 단 한 번 커밋합니다.

## 빌드와 테스트

`rust-toolchain.toml` 이 stable 도구 체인을 지정합니다.

```sh
cargo build --workspace
cargo test --workspace
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
WORLD_ENGINE_ADDR=127.0.0.1:8080 cargo run -p world-engine
```

로그 수준은 `RUST_LOG` 환경 변수로 조절합니다. 예: `RUST_LOG=debug cargo run -p world-engine`

`world-engine` 은 환경변수를 읽습니다.

| 키 | 필수 | 뜻 |
|---|---|---|
| `WORLD_ENGINE_ADDR` | 예 | 바인드 주소 (예: `127.0.0.1:8080`) |
| `WORLD_ENGINE_TIME_SCALE` | 아니오 | 실제 1초당 게임 초 (기본 6). 클라이언트 e2e·수동 시험은 600 정도로 올립니다 |
| `WORLD_ENGINE_SEED` | 아니오 | 개발용 고정 난수 시드(정수). 정하면 조우 판정·상대 종·전투 시드가 모두 같은 수열을 따르므로 같은 입력이면 같은 판이 나옵니다. 없으면 서버 기본 시드를 씁니다 |
| `DATABASE_URL` | 아니오 | PostgreSQL 접속 URL. 있으면 영속 모드(시작 때 마이그레이션 적용·복원), 없으면 메모리 모드 |
| `WORLD_ADMIN_TOKEN` | 아니오 | 관리자 읽기 경로(`/api/ai/usage`·`/api/ai/proposals`) 보호 토큰(`Authorization: Bearer`). 없으면 루프백 접속만 허용합니다. 옛 이름 `WORLD_ENGINE_ADMIN_TOKEN` 은 폐기 예정으로, 새 이름이 없을 때만 대신 읽고 시작할 때 경고합니다 |
| `WORLD_MAX_PLAYERS` | 아니오 | 월드 캐릭터 정원 (1 이상의 정수, 기본 50). 찬 뒤 새 가입은 `WORLD_FULL` 로 거절합니다 ([docs/admin-claim-character.md](docs/admin-claim-character.md)) |
| `WORLD_SIGNUP_OPEN` | 아니오 | 가입 스위치 (`true`/`false`, 기본 켜짐). 꺼지면 새 가입은 `SIGNUP_CLOSED` 로 거절합니다 |
| `WORLD_TRUST_FORWARDED_FOR` | 아니오 | 앞단 프록시(nginx)의 `X-Forwarded-For` 맨 오른쪽 값을 요청자 주소로 믿습니다 (`true`/`false`, 기본 꺼짐). 계정 생성·복구 시도 제한이 이 주소로 셉니다. 프록시가 그 헤더를 덧붙이는 배치에서만 켭니다 ([docs/accounts.md](docs/accounts.md)) |

이동이 끝나거나 이동 중 조우가 나면 같은 월드에서 전투가 자동으로 시작되고, 끝나면 결과(보상·후송·편입)가 월드에 반영됩니다. `DATABASE_URL` 이 없으면 DB 없이 메모리 월드 `dev` 한 개를 들고 있어 재시작하면 초기 상태로 돌아갑니다. 있으면 PostgreSQL 에 저장하고 재시작 때 복원합니다 (아래 "영속"). 엔드포인트: `GET /health`, `GET /worlds/dev/snapshot`, `POST /worlds/dev/actions`.

### 실서버 e2e 가이드: 시드·시간 배율

- 시드를 고정하면(`WORLD_ENGINE_SEED=7`) 세력 틱·사건·국경전·배회 개체가 같은 수열을 따릅니다. 오크 분쟁(식량난 → 정찰대 → 경비대 습격 → 국경 긴장 → 국경전)은 어느 시드에서나 게임 약 4.75일(틱 19, 6시간 간격) 무렵 국경전에 이르고, 개입이 없을 때 국경전 결과는 방어 성공이 대부분이고 점령이 가끔 섞입니다(무인 분포: `cargo test -p world-engine unattended -- --nocapture`).
- 시간 배율은 `WORLD_ENGINE_TIME_SCALE`: 기본 6(6배속). 분쟁 전체를 짧게 보려면 600 정도(게임 4.75일 ≈ 실제 11분), 세력 틱 한 번(게임 6시간)은 배율 600 에서 실제 36초입니다.
- 재시작 시험은 `DATABASE_URL` 을 주고 서버를 껐다 켜세요. 꺼진 시간은 게임 시간으로 따라잡습니다(상한 게임 7일).

### e2e 서버 (엔진 + ai-worker + scheduler-worker, 고배속)

클라이언트 실서버 e2e(client#78)용 서버 한 벌을 한 명령으로 띄웁니다. 일회용 PostgreSQL 컨테이너, `world-engine`(`SCHEDULER_MODE=external`), `scheduler-worker`, `ai-worker` 를 함께 올리고 Ctrl-C 로 모두 내립니다(컨테이너도 삭제). docker 와 `cargo` 가 필요합니다.

```sh
scripts/e2e-server.sh            # AI_MODE=replay (스냅샷이 없으면 mock 으로 내려 띄움)
scripts/e2e-server.sh mock       # 결정적 모의 AI
E2E_PORT=8710 E2E_TIME_SCALE=2000 scripts/e2e-server.sh   # 기본값
```

- 포트 기본 `8710`. **8701(소유자 서버)은 거부**하고, 8702(play-test)는 비어 있을 때만 허용합니다.
- 시간 배율 `E2E_TIME_SCALE` 은 1000~3000(기본 2000). 시드 `E2E_SEED`(기본 7), 재생 폴더 `E2E_SNAPSHOT_DIR`(기본 `ai-snapshots/e2e`), AI Chief 를 켤 세력 `E2E_CHIEFS`, 자동 종료 `E2E_RUN_SECS`.
- 준비되면 `/health` 가 응답하고 `GET /api/ai/status` 에서 모드·폴백·예산을 봅니다. 클라이언트는 `http://127.0.0.1:<포트>` 를 가리킵니다.
- `play-test`(8702)와 같은 환경변수(`AI_MODE`, `LLM_REPLAY_DIR`, `WORLD_ENGINE_TIME_SCALE`, `AI_CHIEF_FACTIONS`)를 받습니다. 스냅샷에 없는 요청은 AI 장애와 같아서 템플릿으로 진행하며 서버는 멈추지 않습니다.
- 녹화(`record`)는 사람이 키를 붙여 한 번 하며 `scripts/ai-record.sh` 가 맡습니다: [docs/ai-record-replay.md](docs/ai-record-replay.md). 스냅샷 폴더 구성은 [ai-snapshots/README.md](ai-snapshots/README.md).
- 시나리오 시험(AI off·mock·replay·장애·예산 초과·고배속·같은 시드)은 `cargo test -p ai-scenario` 입니다(가짜 시계, 몇 초).

## 영속 (PostgreSQL)

로컬 DB 는 `compose.dev.yml` 로 띄웁니다 (비밀번호는 로컬 전용 고정값).

```sh
docker compose -f compose.dev.yml up -d
export DATABASE_URL=postgres://living_world:living_world_dev@127.0.0.1:5432/living_world
WORLD_ENGINE_ADDR=127.0.0.1:8080 cargo run -p world-engine
```

DB 통합 시험은 `scripts/verify-db.sh` (일회용 컨테이너). `scripts/verify.sh` 는 docker 가 없으면 DB 시험을 건너뛴다고 알립니다. 자세한 내용: [docs/persistence.md](docs/persistence.md).

## 라이선스

MIT 라이선스입니다. 자세한 내용은 `LICENSE` 를 참고하십시오.
