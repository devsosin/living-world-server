# REPO_ARCHITECTURE — 폴더 골격

harness `CLEAN_ARCHITECTURE.md` 를 이 워크스페이스에 맞춘 것이다. 겹치는 부분은 이 문서가 이긴다. 아래 중 `domain` 만 구현돼 있고, 나머지는 **다음 이슈가 만들 목표 골격**이다 (빈 모듈 파일은 두지 않는다).

## 규칙

- 기능(도메인) 폴더가 먼저, 계층은 그 안에서 나눈다. 한 파일은 테스트를 뺀 약 250줄 이하, 한 책임.
- 자식 모듈이 생기면 `mod.rs` 는 `mod`·re-export·진입점·단계 순서만 둔다. 타입·변환·검증은 책임 이름 파일로 간다.
- 테스트는 기능 폴더의 `tests.rs`(`#[cfg(test)] mod tests;`) 또는 자식 파일 끝의 `mod tests`.
- 고정 값은 소유한 기능의 `constants.rs`, 오류는 `errors.rs`. `utils`/`helpers`/`common` 금지.
- 의존 방향: `domain` ← `rules`, `protocol` ← `storage`, `ai-client` ← apps. bin 은 다른 bin 에 의존하지 않는다.

## crates/domain (구현됨)

```text
src/
  lib.rs            모듈 선언, EntityId re-export
  ids.rs            EntityId, 문자열 ID newtype (RegionId, LocationId, ...)
  attributes/       Attributes (공유 능력치)
  item/             Item, Inventory
  monster/          MonsterSpecies, EncounterTable
  time/             game_time, calendar, position, constants
  map/              types, graph, validate, interpolate, errors
  character/        types, job, skill, level, progression, constants
  unit/             types, army, errors, constants
  world/            types, loader(JSON 어댑터), validate, errors, constants
data/static_world.json   내장 정적 월드 중 카탈로그 표를 뺀 나머지(지도·세력·영토 등, 가칭 데이터)
../../catalog/seed/      카탈로그 시드(표별 JSON, design/27)
```

## crates/rules (목표)

순수 함수만. 기능별 폴더: `movement/`(경로 소요 시간·도착 판정), `combat/`(명중·피해·도주), `capture/`(포획 성공률), `progression/`(보상·패배 페널티), `probability.rs`(clamp 등 공유 계산). 난수는 인자로 받는다.

## crates/protocol (목표)

`command/`, `job/`, `result/`, `event/` — 계약 타입(serde)과 버전. 도메인 타입은 `domain` 것을 재사용하고, wire 표현의 변환은 각 폴더 `types.rs`.

## crates/storage (목표)

`db/`(Pool·Tx·Error 별칭), `<aggregate>/{repository/{entity,record,<group>}.rs}`, `outbox/`, `job_queue/`. sqlx 는 `repository/`·`db/` 에만. 웹 프레임워크를 모른다.

## crates/ai-client (목표)

lib 형태: `traits.rs`(포트), `errors.rs`, `config.rs`, `<provider>/{mod,client,types,errors,constants}.rs`, `schema/`(AI 출력 계약 파싱·검증). 출력은 검증 전에는 신뢰하지 않는다.

## apps (목표)

- `world-engine` (웹 서비스 형태): `main.rs` 얇게, `lib.rs`, `app.rs`(Router 조립), `config/`, `http/`(extractor·응답), `auth/`, `errors.rs`, `db/`, `<domain>/{mod,handler,usecase,types,dto/,errors,constants}.rs` (예: `actions/`, `snapshot/`, `ws/`, `world_clock/`), 계층은 handler → usecase → repository(`storage` crate) 한 방향.
- `ai-worker`, `sim-worker`, `scheduler-worker` (실행 파일 형태): `main.rs` 얇게, `lib.rs`, `config/`, `<job>/mod.rs`(단계 순서)+매핑 파일, `integrations/world_engine/`(결과·명령 제출 클라이언트). 월드 상태를 직접 쓰지 않는다.
