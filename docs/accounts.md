# 계정과 세션 (SRV-129, D-182 A 게스트 우선 · D-183)

첫 방문에 서버가 **익명 계정**과 **복구 코드**를 만든다. 개인정보를 받지 않는다. 이메일·소셜은 같은 `account_id` 에 나중에 연결한다 (이 API 는 로그인 방식을 `account_id` 뒤에 숨긴다).
클라이언트(#80)는 이 문서만 보면 된다.

## 흐름

1. 저장된 세션이 없으면 `POST /auth/guest` → `session_token` 을 저장하고 **`recovery_code` 를 화면에 한 번 보여 준다** (다시 볼 수 없다: 서버는 느린 해시만 둔다).
2. 이후 모든 요청에 `Authorization: Bearer <session_token>`. 캐릭터가 둘 이상이면 `x-character-id` (WebSocket 은 `?character_id=`).
3. 기기를 잃으면 `POST /auth/recover` 로 같은 계정의 새 세션. 복구 코드는 계속 유효하다.
4. 세션은 **30일 슬라이딩**: 쓰는 동안 만료가 밀린다 (한 시간에 한 번만 쓴다). 만료·로그아웃된 토큰은 401.

## 경로 (`/api` 접두 아래에도 같다)

| 경로 | 요청 | 응답 |
|---|---|---|
| `POST /auth/guest` | 본문 없음 | 201 `{account_id, session_token, expires_at_ms, recovery_code}` |
| `POST /auth/recover` | `{"recovery_code": "XXXXX-XXXXX-XXXXX-XXXXX-XXXXX-XXXXX"}` (대소문자·하이픈·공백 무시, `I`·`L`→`1`, `O`→`0`) | 200 `{account_id, session_token, expires_at_ms}` |
| `POST /auth/logout` | `Authorization: Bearer` | 204 (이 세션만 닫는다, 다른 기기는 그대로) |

오류는 월드 경로와 같은 본문 `{"status":"rejected","code":…,"message":…,"state_version":0}`:

| 코드 | HTTP | 때 |
|---|---|---|
| `UNAUTHENTICATED` | 401 | 토큰이 틀림·만료·로그아웃됨, 복구 코드가 틀림 (어느 쪽인지, 계정이 있는지는 알려 주지 않는다) |
| `RATE_LIMITED` | 429 | 같은 주소의 시도가 너무 잦음 |

## 요청자와 캐릭터 소유

- **헤더 없음** = 계정 도입 전 계약(`Legacy`): **소유 없는 캐릭터만** 만진다. 8701 의 소유자 캐릭터는 관리자가 `claim-character` 로 계정에 묶기 전까지 이 길로 계속 쓴다 ([admin-claim-character.md](admin-claim-character.md)).
- **`Authorization: Bearer` 있음**: 그 계정이 소유한 캐릭터만. 토큰이 틀리면 `Legacy` 로 봐주지 않고 401 이다 (만료된 세션이 소유 없는 캐릭터를 건드리지 못한다). 남의 캐릭터는 403 `FORBIDDEN`, 계정에 캐릭터가 없으면 404 `TARGET_NOT_FOUND`.
- **브라우저 WebSocket** 은 헤더를 못 붙인다. `new WebSocket(url, ["bearer.<session_token>"])` 로 하위 프로토콜에 싣는다 (URL 쿼리에 넣지 않는다: 접속 기록에 남는다). 서버는 그 값을 그대로 골라 응답한다. 비브라우저는 `Authorization` 헤더도 된다. 토큰이 틀리면 업그레이드 전에 401.

## 시도 제한과 보안

| 대상 | 한도 (IP 하나) |
|---|---|
| `POST /auth/guest` | 10회 / 1시간 |
| `POST /auth/recover` | 10회 / 15분 (성공도 센다) |

- 주소는 TCP 상대 주소다. nginx 뒤에서는 모두 프록시 주소로 보이므로, 프록시가 `proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;` 를 붙이는 배치에서 `WORLD_TRUST_FORWARDED_FOR=true` 로 켠다 (맨 오른쪽 값, 프록시가 덧붙인 것만 믿는다). 한도는 메모리에만 있어 재시작하면 비워진다.
- 세션 토큰: 무작위 256비트, 저장은 SHA-256. 복구 코드: 30자(100비트 비밀 + 10자 찾기 열쇠), 비밀 부분은 **argon2id** 로 저장. 검증은 argon2 의 상수 시간 비교, 열쇠가 없는 시도도 같은 해시 비용을 들인다. 동시에 도는 해시는 4개로 제한한다.
- 토큰·복구 코드는 로그·오류·`Debug` 어디에도 쓰지 않는다 (`Secret` 타입). 로그에는 계정 ID 만 남는다.

## 캐릭터 만들기와 내 정보 (PR 2)

| 경로 | 요청 | 응답 |
|---|---|---|
| `GET /me` | `Authorization: Bearer` | 200 `{account_id, characters: [{character_id, name, level}], can_create_character}` |
| `POST /characters` | `Authorization: Bearer`, `{"name": "…"}` | 201 `{character: {character_id, name, level}}` |

- 둘 다 로그인이 필요하다 (세션 없음 → 401 `UNAUTHENTICATED`).
- `POST /characters` 는 정적 월드의 **시작 상태**(왕국 시작 지점, 레벨 1)로 새 캐릭터를 만든다. 계정당 하나이고(이미 있으면 422 `INVALID_ACTION`), 이름은 공백을 다듬은 1~16자·제어 문자 없음·월드에서 유일하다(어기면 422 `INVALID_ACTION`).
  가입이 닫혔으면 422 `SIGNUP_CLOSED`, 정원(`WORLD_MAX_PLAYERS`, 소유 없는 캐릭터도 센다)이 찼으면 422 `WORLD_FULL` ([admin-claim-character.md](admin-claim-character.md)).
- `can_create_character` 는 지금 만들 수 있는지(가입 열림 + 정원 여유 + 이 계정에 캐릭터 없음)다. 클라이언트는 이걸로 "캐릭터 만들기" 화면을 보일지 정한다.
- 만든 뒤 월드 요청에는 `x-character-id: <character_id>` (생략하면 계정의 첫 캐릭터, WebSocket 은 `?character_id=`).
- 소유 계정은 캐릭터 행이 처음 저장될 때 함께 기록된다 (한 트랜잭션). 이후 상태 저장은 소유를 바꾸지 않는다.
- 저장: 마이그레이션 `0023_accounts.sql` (`accounts`, `account_sessions`). 메모리 모드는 재시작하면 계정이 사라진다.
