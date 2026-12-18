# AI 녹화·재생 (D-115·D-117)

시험과 고배속(1000~3000배) e2e 는 실호출 없이 `AI_MODE=replay`(또는 `mock`)로만 돈다. 키는 사람이 붙여 몇 번만 녹화한다.

## 모드

- `off`: AI 를 부르지 않는다(기본).
- `mock`: 결정적 모의 응답. 폴더도 키도 필요 없다.
- `replay`: `LLM_REPLAY_DIR` 의 스냅샷만 읽는다. 실호출 없음, 키 불필요. 폴더가 없으면 시작이 실패하고(`ReplayDirMissing`), 요청에 맞는 스냅샷이 없으면 그 호출이 `NoRecording`(계층·prompt_version 표시)으로 실패한다(→ 폴백).
- `record`: 실호출하며 응답을 `LLM_REPLAY_DIR` 에 저장한다. 사람이 손으로만 쓴다.
- `live`: 실호출.

## 스냅샷 한 벌 녹화하기 (한 번만)

1. `AI_LLM_CONFIG` 에 라우팅 파일(`config/llm.example.toml` 참고)을 두고, 공급자 키는 환경변수(`OPENAI_API_KEY` 등)로만 준다. 키 값을 파일·명령 기록에 남기지 않는다.
2. 녹화 폴더를 정한다. 저장소 안이면 `ai-snapshots/`.
3. 시나리오(시험 월드·고정 시드)를 한 번 돌린다:

   ```sh
   AI_MODE=record LLM_REPLAY_DIR=ai-snapshots AI_LLM_CONFIG=config/llm.toml \
     cargo run -p world-engine   # 또는 ai-worker
   ```
4. 이후 시험·e2e:

   ```sh
   AI_MODE=replay LLM_REPLAY_DIR=ai-snapshots cargo run -p world-engine
   ```

요청 해시에 prompt_version·system·messages·스키마·thinking·max_output_tokens·공급자·모델이 들어간다. 프롬프트·모델을 바꾸면 해시가 달라지므로 3번을 다시 한다. 스냅샷에는 키·헤더 값이 없다(`snapshots_hold_no_key_values` 시험).

## 녹화 스크립트와 폴더 구성 (SRV-169)

폴더는 `ai-snapshots/e2e/` 한 벌이다 ([ai-snapshots/README.md](../ai-snapshots/README.md)). 소유자가 키를 붙여 한 번 실행한다:

```sh
cp config/llm.example.toml config/llm.toml   # 모델 이름을 채운다 (키 값은 쓰지 않는다)
OPENAI_API_KEY=... ANTHROPIC_API_KEY=... \
AI_LLM_CONFIG=config/llm.toml scripts/ai-record.sh 15
```

`scripts/ai-record.sh` 는 e2e 서버(`scripts/e2e-server.sh record`)를 시드 7·2000배로 15분 돌려 응답을 `ai-snapshots/e2e/` 에 쌓고 끝낸다. 환경변수 이름은 `AI_MODE=record` + `LLM_REPLAY_DIR` 이다(`LLM_REPLAY_MODE` 가 아니다).
재생 e2e 는 시드·배율이 같으면 같은 요청을 만들어 스냅샷이 맞는다. 실제 시간으로 도는 서버는 호출 시각이 조금씩 달라 어긋난 요청은 `NoRecording` 으로 템플릿 폴백이 된다(멈추지 않는다). 요청까지 완전히 같은 재생은 가짜 시계 시나리오(`cargo test -p ai-scenario`, `a_recorded_run_replays_identically_without_any_live_call`)가 확인한다.

## 라우팅을 환경변수로만 (SRV-168, D-171)

`AI_LLM_CONFIG` 파일 없이 `LLM_<WORLD|CHIEF|NPC>_PROVIDER` 와 `_MODEL` 만으로 등급을 정할 수 있다(`openai|anthropic`; Gemini 는 쓰지 않는다 — 소유자 결정 2026-12-18). 폴백은 `LLM_<등급>_FALLBACK_PROVIDER`·`_FALLBACK_MODEL` 이고 주 공급자와 달라야 한다. 파일이 있으면 같은 이름의 환경변수가 파일 값을 덮어쓴다. 키는 `OPENAI_API_KEY`·`ANTHROPIC_API_KEY`. 키가 없고 폴백도 못 쓰는 등급은 시작 로그에 `AI 등급을 쓸 수 없다` 로 남고(키 값은 없다) 그 계층만 템플릿으로 내려간다. ai-worker 는 시작할 때 공급자별 `key_present=yes|no` 를 남기고, `GET /api/ai/status` 의 `providers` 에도 같은 값을 싣고, `provider_auth` 에 공급자별 마지막 인증 결과(`ok`·`rejected`·`unknown`)를 싣는다. 401/403 으로 거부당한 공급자는 `rejected` 로 보이고, 다음 호출이 통과하면 `ok` 로 돌아온다(키 값은 어디에도 없다).

`replay` 도 `LLM_<등급>_PROVIDER`·`_MODEL`(또는 라우팅 파일)이 있으면 같은 공급자·모델을 요청 해시에 넣는다. 실공급자로 `record` 한 스냅샷은 같은 `LLM_*` 설정으로 `replay` 해야 맞는다. 모의로 녹화한 스냅샷(`ai-snapshots/e2e/`)은 `LLM_*` 를 비워 두고 재생한다.

## 기본 라우팅 (소유자 결정 2026-12-18, #299)

라우팅 파일도 `LLM_<등급>_PROVIDER`·`_MODEL` 도 없는 등급은 코드 기본값을 쓴다(`DEFAULT_TIER_ROUTING`): World = `anthropic/claude-opus-5-5`, Chief = `anthropic/claude-opus-5-5`, NPC = `anthropic/claude-haiku-5-5`, 생각 모드는 모두 `level`(8702 모델 비교 결과). 등급마다 OpenAI 폴백이 붙는다(`LLM_<등급>_FALLBACK_*`): World = `openai/gpt-6.3-astra`, Chief = `openai/gpt-6.2-sol`, NPC = `openai/gpt-6-luna`. Anthropic 키가 없거나 호출이 401/403 으로 거부되면(일시 오류 포함) llmapi 라우터가 폴백 공급자로 한 번 더 부르고, 폴백도 실패할 때만 템플릿으로 내려간다. 폴백으로 답한 호출은 사용량 행의 공급자가 폴백 공급자로 남고(`/api/ai/usage`), ai-worker 로그에 `AI 공급자 폴백` 줄(주·폴백 공급자 이름과 오류 분류, 키 없음)이 남는다. Gemini 는 쓰지 않으므로 llmapi 의 `gemini` 기능을 끄고 빌드한다(어댑터 미포함: 설정해도 "쓸 수 없는 공급자" 로 템플릿으로 내려간다). 등급 하나라도 환경변수로 정하면 그 등급은 기본값을 버리고 환경변수만 따르며, 나머지 등급은 기본값을 유지한다. 라우팅 파일이 있으면 기본값은 쓰지 않는다. 그래서 `live`·`record` 는 라우팅 설정 없이 `ANTHROPIC_API_KEY` 만 있어도 켜지고, 키가 없는 공급자의 등급은 템플릿으로 내려간다. `replay` 는 라우팅(파일·환경변수)을 지정했을 때만 공급자·모델을 요청 해시에 넣으므로, 기본값으로 녹화한 스냅샷은 같은 `LLM_*` 값을 지정해 재생한다.

## 모델 비교 도구 (`tools/ai-compare`, #299)

같은 사례(정적 월드에서 서버가 만드는 것과 같은 입력 요약·요청)를 공급자·모델별로 보내 스키마 통과, 서버 검증 통과, 지연, 토큰, 비용을 잰다. 사례는 World 4, Chief 4, NPC 5(대사 2·연출 2·의뢰 1)이고 응답은 서버와 같은 `parse_*`·`validate` 로 판정한다.

```sh
# 키는 환경변수로만 준다 (값을 파일·기록에 남기지 않는다). 단가 파일: AI_PRICE_TABLE (config/llm-prices.example.toml 형식)
cargo run -p ai-compare --release -- 결과.jsonl \
  world=anthropic:claude-opus-5-5:level chief=anthropic:claude-opus-5-5:level npc=anthropic:claude-haiku-5-5:level \
  world=openai:gpt-6.3-astra chief=openai:gpt-6.2-sol npc=openai:gpt-6-luna
```

인자는 `등급=공급자:모델[:thinking모드]` 이고, 결과는 호출 하나당 한 줄 JSON(응답 원문 포함, 키 없음)이다. 호출 실패의 오류 본문(`invalid request: …`)도 그대로 남아 스키마·모델 이름 문제를 바로 볼 수 있다. 실호출이라 비용이 든다(사례 13개 × 모델 수).
