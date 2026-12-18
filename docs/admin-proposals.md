# AI 제안 검토 큐와 관리자 API (SRV-179)

AI 가 낸 제안은 검토 큐(`review_proposals`)에 쌓이고, 관리자가 승인한 뒤에만 엔진이 **기존 제안 검증 경로**(`evaluate_in`, ai-worker 제안과 같은 길)로 다시 검증해 적용한다.
큐는 검증 규칙을 따로 갖지 않는다. 승인 전에는 어떤 클라이언트에도 보이지 않고 월드 상태도 바뀌지 않는다. 결정 근거: D-110·D-111·D-112·D-194.

## 켜기와 인증

- 환경변수 `WORLD_ADMIN_TOKEN`(옛 `WORLD_ENGINE_ADMIN_TOKEN` 별칭은 #134 PR) 이 있을 때만 `/admin/*` 가 켜진다. 없으면 경로가 없어 **404**.
- 모든 요청에 `Authorization: Bearer <토큰>` 이 필요하다. 틀리거나 없으면 **401** `{"error":"unauthorized"}`. 역할은 하나, 계정 없음. 토큰 값은 로그·응답에 쓰지 않는다.
- 같은 경로가 `/api` 접두 아래에도 있다 (`/api/admin/proposals`). 클라이언트 SPA 의 `/admin` 화면 경로와 겹치지 않도록 SPA 는 `/api/admin/*` 를 쓴다.
- 오류 본문은 `{"error": "<코드>"}`: `unauthorized`(401), `not_found`(404), `bad_status`·`proposal_id_changed`·`layer_changed`(400), `not_pending`(409), `unavailable`(503).

## 상태와 전이

`pending` →(승인) `approved` → `applied` | `invalid`, `pending` →(거부) `rejected`, `pending` →(수정) `pending`.
`approved` 는 승인 직후 재검증 중인 순간 상태다. 전이는 현재 상태가 맞을 때만 일어나고(DB 행 잠금), 아니면 **409 `not_pending`** 이라 같은 항목을 두 번 적용할 수 없다.

## 경로

| 메서드 경로 | 요청 | 응답 |
|---|---|---|
| `GET /admin/proposals?status=&limit=` | `status`: `pending`·`approved`·`applied`·`rejected`·`invalid`(없으면 전부), `limit` 최대 200 | `ReviewList { items: ReviewItem[] }` (오래된 것부터) |
| `GET /admin/proposals/{id}` | | `ReviewDetail` = `ReviewItem` 필드 + `audit: ReviewAuditEntry[]` (시간순) |
| `PUT /admin/proposals/{id}` | `ReviewEdit { proposal: ProposalEnvelope, note? }` (대기 중만. `proposal_id`·`layer` 는 같아야 함) | `ReviewItem` |
| `POST /admin/proposals/{id}/approve` | 본문 없음 | `ReviewApproved` = `ReviewItem` 필드 + `decision: ProposalDecided` |
| `POST /admin/proposals/{id}/reject` | `ReviewReject { note? }` (본문 생략 가능) | `ReviewItem` |

타입은 `crates/protocol/src/ai/review.rs`.

- `ReviewItem { id, status, layer, proposal, created_ms, decided_ms?, note? }` — `proposal` 은 `ProposalEnvelope`(수정하면 고친 값), 시각은 서버 Unix ms.
- `ReviewAuditEntry { action, at_ms, before?, after?, note? }` — `action`: `submitted`·`edited`·`approved`·`rejected`·`applied`·`invalid`. 수정은 전·후 본문이 남는다.
- 승인은 먼저 `approved` 로 잡고 재검증한다. 통과하면 `applied`, 걸러지면 **HTTP 200** 에 `status: "invalid"`, `note`/`decision.reject_reason` 에 사유 코드(`ProposalDecided` 와 같은 코드). 월드가 멈춰 있으면 503 이고 항목은 `invalid`(`world_unavailable`).
- 승인한 제안은 검토한 사람이 지금 상태를 보고 정했으므로 `based_on_version` 만 현재 버전으로 맞춘 뒤 검증한다(낡음 검사 면제). 나머지 규칙·중복(`proposal_id`)·예산 검사는 그대로다.
- 수정은 형식(스키마)만 읽을 때 걸러진다. 규칙 검증은 승인할 때 한 번이다.

## 큐에 넣기

`Command::ReviewProposal(ProposalEnvelope)` (`kind: "review_proposal"`) 를 명령 큐로 제출하면 엔진(외부 스케줄러 모드)이 검토 큐에 쌓는다. 같은 `proposal_id` 는 한 번만 들어간다. 검증·적용은 하지 않는다.
어느 제안을 직접 적용하지 않고 검토로 돌릴지(예: 새 직업 제안, SRV-180)는 그 제안을 만드는 쪽이 이 명령을 쓰는 것으로 정한다. 지금 ai-worker 의 Chief·World 제안은 D-107 대로 그대로 검증·적용된다.

## 감사

모든 결정(제출·수정·승인·거부·적용·재검증 실패)은 상태 전이와 같은 트랜잭션으로 `review_proposal_audit` 에 한 줄씩 남고 지우지 않는다. 운영 감사 로그(#134)가 생기면 같은 조작을 거기에도 남긴다 (D-194 A).
