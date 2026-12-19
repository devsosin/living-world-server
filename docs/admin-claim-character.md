# 캐릭터 claim 과 가입 정원 (SRV-513, D-184)

## 가입 정원·스위치

| 환경변수 | 기본 | 뜻 |
|---|---|---|
| `WORLD_MAX_PLAYERS` | 50 | 월드가 가질 수 있는 캐릭터 수 (1 이상의 정수, 소유 없는 캐릭터도 센다) |
| `WORLD_SIGNUP_OPEN` | `true` | 가입 스위치 (`true`/`false`, `1`/`0`, `on`/`off`) |

틀린 값이면 시작하지 않는다. 새 캐릭터를 받는 코드는 `WorldState::admit_new` 를 거쳐야 하고, 닫혔으면 `SIGNUP_CLOSED`, 정원이 찼으면 `WORLD_FULL`(둘 다 422)로 거절한다.
저장본을 되살리는 길(`admit`)은 정원을 보지 않아 정원을 줄여도 이미 있는 캐릭터는 그대로다. 가입 경로 `POST /characters` ([accounts.md](accounts.md))가 `WorldState::enroll`(= `admit_new`)과 `SignupError::rejection` 으로 이 규칙을 쓴다.

## claim: 소유 없는 캐릭터를 계정에 묶기

계정 도입 전부터 있던 캐릭터(8701 소유자 캐릭터, 8702)는 소유 계정이 없다. 먼저 접속한 사람이 가져가지 못하도록 **관리자 토큰이 있는 호출로만** 묶는다.

`POST /admin/accounts/{account_id}/claim-character` (`/api` 접두 아래에도 있다), `Authorization: Bearer $WORLD_ADMIN_TOKEN`, 본문 `{"character_id": <번호>}`.

| 결과 | 응답 |
|---|---|
| 묶었다 | 200 `{account_id, character_id, outcome: "assigned"}` |
| 이미 그 계정의 것 (되풀이, 멱등) | 200 `outcome: "already_owned"` |
| 다른 계정의 것 | 409 `{"error":"owned_by_other"}` (바꾸지 않는다) |
| 없는 캐릭터 | 404 `not_found` |
| 계정 ID 모양이 틀림 (비어 있음·공백·제어 문자·128자 초과) | 400 `bad_account_id` |
| 토큰 없음·틀림 / `WORLD_ADMIN_TOKEN` 미설정 | 401 / 404 |

묶기와 감사 기록은 한 트랜잭션이고 거절된 시도도 `admin_audit` 표에 남는다 (`action = claim_character`, `subject` = 계정 ID, `detail` = `{character_id, outcome}`, 지우지 않는다). 토큰 값은 기록·로그·응답 어디에도 쓰지 않는다.
DB 가 없는 메모리 모드에서는 저장소에 캐릭터가 없어 404 다 (영속 모드에서만 쓴다).

### 실행 방법 (소유자가 나중에, 로그인 방식 D-182 가 정해지고 계정이 생긴 뒤)

```bash
WORLD_ADMIN_TOKEN='<토큰>' scripts/claim-character.sh http://127.0.0.1:8701 <계정 ID> <캐릭터 번호>
```

같은 호출을 직접 하려면:

```bash
curl -X POST -H "Authorization: Bearer $WORLD_ADMIN_TOKEN" -H 'Content-Type: application/json' \
  -d '{"character_id": <캐릭터 번호>}' http://127.0.0.1:8701/admin/accounts/<계정 ID>/claim-character
```

캐릭터 번호는 소유자 캐릭터의 `character.id` (스냅샷 `GET /worlds/dev/snapshot`) 다. 돌려준 뒤 그 계정으로 로그인하면 이 캐릭터가 계정의 것이다.
