# 월드 영속 (PostgreSQL + SQLx)

결정 D-001 A(소유자, 2026-12-14): 월드 상태는 `storage` 포트 뒤의 PostgreSQL 에 저장한다. 설계 근거는 workspace `docs/design/13`·`14`·`15`.

## 구조

| 위치 | 역할 |
|---|---|
| `crates/storage` | 포트 `WorldStorage`(load / commit / events_after(캐릭터) / recent_events(캐릭터)), PostgreSQL 어댑터 `PgStorage`, 시험용 `MemoryStorage`. SQL 은 이 crate 안에만 있다 |
| `migrations/` | sqlx 마이그레이션 (`world_events` 추가 전용(캐릭터별 기록: PK `(world_id, character_id, seq)`), `world_snapshots`, `scheduler_jobs`, `roamer_states`). 적용한 파일은 고치지 않고 새 번호를 더한다 |
| `apps/world-engine/src/world/persist/` | 상태 ↔ 저장 문서(`doc.rs`), 쓰기 길(`persister.rs`), 시작 복원(`start.rs`) |
| `apps/world-engine/src/boot.rs` | 시작 순서: 연결 → 마이그레이션 → 카탈로그 시드 적용 → 복원 → 시계 → 저장 태스크 → 수신 |

## 쓰기

월드 액터(단일 writer)가 작업 하나를 끝낼 때마다 `Persister::record` 가 새 이벤트와 저장본을 outbox 에 넣는다(비차단). 별도 태스크가 모아서 **한 트랜잭션**으로 쓴다: 이벤트(`ON CONFLICT DO NOTHING` 이라 재시도 안전) + 스냅샷 upsert + 예약 작업·배회 개체 상태 교체. 저장본은 최신 것만 남기고(coalesce) 이벤트는 순서대로 쌓는다. 응답은 쓰기를 기다리지 않는다(write-behind): 비정상 종료 때 마지막 묶음 하나를 잃을 수 있고, 정상 종료(SIGTERM·Ctrl-C)는 남은 것을 모두 쓴다. DB 가 오래 안 되면 대기 이벤트 `PERSIST_PENDING_EVENT_LIMIT` 를 넘는 오래된 것부터 버리고 오류 로그를 남긴다(상태는 저장본에 남는다).

## 카탈로그 (design/27, D-046 B · D-047)

종·아이템·스킬·드롭표·상점·던전 같은 정적 정의는 월드 상태와 **다른 스키마 `catalog`** 에 둔다(`migrations/0003_catalog_schema.sql`, 추가 전용). 플레이어·월드 상태는 `public` 그대로다.

- 원본은 저장소의 시드 `catalog/seed/<table>.json`(표 하나 = 파일 하나, 행은 id 순·한 줄 한 객체, 키 순서·직렬화 고정). 바꾸는 길은 시드를 고치는 PR 하나다. `cargo run -p catalog-fmt` 가 정규형으로 쓰고 `scripts/verify.sh` 가 `--check` 로 형식 위반을 막는다. 지도·세력·영토·시작 캐릭터는 `crates/domain/data/static_world.json` 에 남는다.
- 표: `species` `items` `skills` `unit_skills` `classes` `variant_titles` `variant_traits` `unit_jobs`(0012) `training`(0013) `training_stages`(0014) `dungeons` `drop_tables` `shops` `taverns` `npcs`(열 `id`·`data jsonb`·`version`·`updated_at`·`retired_at`), `meta`(한 행: 변경 번호·내용 해시·커밋), `changes`(행 변경 기록). 앞의 일곱째까지 중 `unit_skills`·`classes`·`variant_*` 는 구조만 있고 비어 있다(직업·변이 데이터화는 SRV-122).
- **적용(SRV-120)**: 엔진이 시작 때(마이그레이션 직후, 복원 전) 시드를 `catalog` 에 멱등 적용한다. 행 단위로 비교해 달라진 행만 쓰고, 한 트랜잭션(advisory lock)에서 `catalog.changes`(insert·update·retire 한 줄씩)와 `catalog.meta`(`catalog_version` +1, `content_hash`, `source_commit`)를 갱신한다. 같은 시드를 다시 적용하면 변경 0건이라 재시작해도 번호가 늘지 않는다. 시드에서 사라진 ID 는 **지우지 않고** `retired_at` 을 채운다(월드 저장본이 ID 를 참조하므로. 다시 나타나면 되살림). 적용은 `catalog` 스키마만 쓴다(`public` 불변, DB 시험으로 확인).
- **읽기(SRV-121)**: 적용 직후 엔진이 `catalog` 를 읽어 `StaticWorld`(메모리)를 만든다(`boot::load_catalog_world`). 요청마다 DB 를 읽지 않고 재시작 때만 갱신된다. 시작 로그에 `catalog_version`·`content_hash`·변경 행 수가 남는다. 은퇴한 행은 `species`·`items`·`skills` 정의만 남기고(기존 저장본의 ID 참조가 풀리게) 드롭표·상점·던전은 뺀다. 지도·세력 등 나머지(`static_world.json`)가 은퇴한 ID 를 쓰면 검증이 실패해 시작하지 않는다. DB 에서 만든 월드와 시드에서 만든 월드가 같음은 시험이 고정한다.
- `source_commit` 은 환경변수 `WORLD_ENGINE_SOURCE_COMMIT`(선택, 없으면 null)이다.
- **8701·8702 반영**: 둘 다 엔진을 최신 develop 으로 다시 빌드해 시작하면(`play/refresh.sh`, `play-test/refresh.sh`) 그 시작에서 시드가 적용된다. 별도 스크립트 수정이 필요 없고 플레이어 데이터(`public`)는 그대로다. 메모리 모드(`DATABASE_URL` 없음)는 적용 없이 시드를 그대로 쓴다.
- **읽기 전용 역할 `catalog_reader`**(`migrations/0004`, 로그인 불가, `catalog` SELECT 만): 에이전트는 8702 db 컨테이너에서 읽는다.

```sh
docker exec living-world-test-db psql -U world -d world -c \
  "set role catalog_reader; select version, table_name, id, op, at from catalog.changes where version > 0 order by version, table_name, id"
docker exec living-world-test-db psql -U world -d world -c \
  "set role catalog_reader; select catalog_version, content_hash, source_commit, applied_at from catalog.meta"
```

## 저장하는 것 / 안 하는 것

- 저장: 캐릭터·부대·보류 포획·전술, 진행 중 이동(경로·출발 시각), 조우·쿨다운, 난수 상태(`rng`)·시드, 번호표(`last_*`), 보상·포획 장부, 예약 작업 큐(만기·등록 번호·종류), 배회 개체의 `respawn_at`, 시계(게임 시각·저장 시각·배율·흐름 여부), `state_version`, 최근 이벤트. **이벤트 기록은 캐릭터마다 따로** 저장한다(순번은 캐릭터마다 1 부터, 캐릭터 문서의 `last_seq` 가 마지막 순번): 월드 사건(세력 소식·사건·전쟁 보고)은 모든 캐릭터의 기록에 한 줄씩 남는다. 월드 저장본의 `last_seq` 는 기본 캐릭터의 것이고, AI 연출 서술(ai-worker)은 기본 캐릭터의 기록을 따른다.
- 저장 안 함: 정적 월드 데이터(지도·카탈로그·개체 정의 — 시작 때 코드에서 다시 만든다), 멱등 키 기록, 이동 서술 장부(`TravelLog`), 주변 갱신 장부(`NearbyBus`). 재시작 뒤 서술 빈도 제한이 새로 시작하고 같은 멱등 키가 다시 오면 새 요청으로 본다.
- 진행 중이던 전투는 이어지지 않는다: 저장본에 전투를 담지 않고 그 조우도 버린다(시계는 멈춘 채로 저장).

## 복원

`load` 로 가장 최근 저장본을, 캐릭터마다 `recent_events` 로 최근 이벤트를 읽어 이벤트 로그를 되살린다. 저장본 뒤에 이벤트가 더 있으면(수동 복구 등) 이어 붙인다. 저장본과 이벤트가 한 트랜잭션이라 보통은 없다. `state_version`·`seq` 는 저장본에서 이어진다.

## 재시작 따라잡기 (D-009, SRV-35)

시작 순서: DB 마이그레이션 → 저장본 복원 → **따라잡기** → 시계 시작 → 수신 시작(HTTP·WebSocket).

- 꺼져 있던 실제 시간 = 지금(`unix_ms`) − 저장본의 `saved_at_ms`. 현재 배율을 곱해 게임 시간으로 바꾸고 **게임 7일**(`CATCH_UP_CAP_GAME_SECONDS`)을 상한으로 한다. 더 오래 꺼져 있었어도 시계는 7일만 앞선다(나머지는 버린다). 시계는 `저장 게임 시각 + 따라잡은 시간` 에서 흐르기 시작한다.
- 밀린 예약 작업(이동 도착·10분 조우 판정)은 일반 확정 경로로 만기 순서대로 처리한다. 이동은 도착·조우 판정까지 진행한다. 난수는 저장된 시드 상태에서 이어지므로 **같은 저장본·같은 경과 시간이면 같은 결과**다.
- 조우가 나와도 전투는 시작하지 않고 조우 상태로 남긴다(접속한 플레이어가 이어 간다. 부재중 자동 전투를 만들지 않는다). 저장 당시 전투 중이던 시계(멈춤)는 따라잡지 않고 그 전투는 끊긴 것으로 버린다.
- 따라잡은 이벤트·상태는 보통 쓰기 길로 저장된다. 따라잡기 완료 이벤트(`catch_up_completed`)는 계약(protocol)에 없어 만들지 않았다: 필요하면 docs 먼저. 지금은 시작 로그(`tracing`)에만 남는다.
- 끊긴 전투의 종결(D-018)·따라잡기·재시작 요약(`catch_up_completed`)은 **캐릭터마다** 한다: 전투가 끊긴 캐릭터는 자동 조종으로 끝까지 다시 돌려 확정하고(멈춘 시계는 다시 돌린 틱 수의 합만큼 미룬다), 요약은 캐릭터마다 자기 기록에서 센다.
- 저장본의 `saved_at_ms` 는 마지막 *변경* 시각이다. 그 뒤 변경 없이 흐른 시간도 같은 배율로 게임 시간에 반영되므로 시계가 어긋나지 않는다(배율을 바꿔 재시작하면 새 배율로 계산한다).

## 설정

| 키 | 뜻 |
|---|---|
| `DATABASE_URL` | PostgreSQL 접속 URL. 없으면(또는 비면) 메모리 모드: 재시작하면 새 월드이고 기존 시험·play 구성이 그대로 돈다 |

TLS 는 아직 켜지 않았다(로컬·내부망 가정). 운영 전에 sqlx 의 `tls-rustls` 기능을 더한다.

## 로컬 개발

```sh
docker compose -f compose.dev.yml up -d                 # Postgres 16 (127.0.0.1:5432, 로컬 전용 고정 비밀번호)
export DATABASE_URL=postgres://living_world:living_world_dev@127.0.0.1:5432/living_world
WORLD_ENGINE_ADDR=127.0.0.1:8080 cargo run -p world-engine   # 시작 때 마이그레이션을 적용한다
docker compose -f compose.dev.yml down -v               # 정리 (데이터 포함)
```

## 시험

- `cargo test --workspace` — DB 없이 돈다(단위 시험 + `MemoryStorage` 로 한 재시작 시험). DB 시험은 `#[ignore]`.
- `scripts/verify-db.sh` — 일회용 PostgreSQL 16 컨테이너(`verify-pg-*`)를 띄워 마이그레이션 적용 후 `--ignored` 시험을 돌리고 컨테이너를 지운다. docker 필요.
- `scripts/verify.sh` — 전체 검증. docker 가 있으면 DB 시험까지, 없으면 "SKIPPING DB integration tests" 를 알리고 건너뛴다(요약에도 남는다).

## 카탈로그 덤프·복원·차이 (SRV-123)

`catalog` 스키마만 다룬다(`public` 의 월드·플레이어 상태는 덤프에 없고 복원이 건드리지 않는다). DB 에는 컨테이너 안 `psql`/`pg_dump` 로 닿는다(db 포트는 호스트에 열지 않는다). 기본 컨테이너는 8702 의 `living-world-test-db`이고(`CATALOG_DB_CONTAINER`·`CATALOG_DB_USER`·`CATALOG_DB_NAME` 로 바꿈), **소유자의 8701(`living-world-play-*`)은 스크립트가 거부한다.**

| 스크립트 | 하는 일 |
|---|---|
| `scripts/catalog-dump.sh [--raw] [-o file]` | `catalog` 덤프. 기본(stable)은 시각을 고정값으로, 행을 정렬해 같은 내용이면 같은 파일(커밋용 `catalog/catalog.dump.sql`). `--raw` 는 실제 시각을 담은 백업용 |
| `scripts/catalog-restore.sh [file]` | `catalog` 스키마를 통째로 지우고 덤프로 되살린다(한 트랜잭션, 실패하면 그대로). 실행 중 엔진은 시작 때 읽은 값을 계속 쓰므로 복원 뒤 refresh 로 다시 시작한다 |
| `scripts/catalog-diff.sh [git-ref]` | 그 ref 의 시드(`git show <ref>:catalog/seed/*.json`)와 실행 중 DB 의 차이를 `<표> <id> <insert\|update\|retire>` 로 보여 준다(읽기만). 아직 develop 에 안 들어간 PR 의 시드는 이것으로 비교 |
| `scripts/catalog-check.sh [--update]` | 일회용 PostgreSQL 에 마이그레이션과 시드를 적용해 덤프를 만들고 커밋된 덤프와 비교한다. 복원이 `public`(검사용 표 3행)을 건드리지 않고 복원 뒤 덤프가 같음도 확인한다. `--update` 는 커밋할 덤프를 다시 만든다 |

- 덤프는 **시드의 파생물**이다: 시드를 고친 PR 은 `scripts/catalog-check.sh --update` 로 `catalog/catalog.dump.sql` 도 갱신하고, `scripts/verify.sh`(DB 단계)가 "시드를 적용한 새 DB 의 덤프 = 커밋된 덤프" 를 확인한다. 커밋된 덤프의 변경 기록은 "새 DB 에 시드를 처음 적용한" 것뿐이다. 실제 DB 의 변경 이력까지 백업하려면 `--raw` 를 쓴다.
- 시드 적용만 따로 하려면 `cargo run -p catalog-apply`(`DATABASE_URL`, 선택 `WORLD_ENGINE_SOURCE_COMMIT`). 엔진이 시작 때 하는 것과 같다.
- `play/refresh.sh`·`play-test/refresh.sh` 는 워크스페이스 파일(저장소 밖)이다. 엔진이 시작 때 시드를 적용하므로 **수정이 필요 없다**. 덤프 복원을 refresh 에 엮을지는 소유자 결정이다.

### 8702 에서 refresh → 질의 → reset

```sh
play-test/refresh.sh                     # 최신 develop 으로 재빌드, DB 볼륨 유지 → 시작 때 시드 적용
docker exec living-world-test-db psql -U world -d world -c \
  "set role catalog_reader; select version, table_name, id, op from catalog.changes order by version desc, table_name, id limit 20"
scripts/catalog-diff.sh origin/develop   # (선택) 다른 ref 의 시드와 비교
play-test/reset.sh                       # down -v: 변경 기록도 지워진다. 시드·덤프는 저장소에 있으므로 괜찮다
```

## 옛 스탯 체계 저장본 (D-140, RULE_VERSION 17)

- 저장본(`StateDoc`)에 `stats_schema`(지금 1)를 적는다. 없거나 낮은 저장본은 이행하지 않고 복원을 거부한다(`PersistError::LegacyCharacter`). 엔진은 시작하지 않고 0 이 아닌 코드로 끝난다. 월드 저장소는 건드리지 않는다.
- 초기화는 저장소를 비우는 운영 절차다(테스트 서버 `play-test/reset.sh`, 실서버는 소유자). 이벤트 로그가 추가 전용이라 엔진 안에서 지우지 않는다.
- 새 스탯 필드(`allocated`·`trained`·`unspent_points`)는 읽을 때 기본값이 있지만, 위 거부 때문에 옛 캐릭터가 이 기본값으로 열리는 일은 없다.
