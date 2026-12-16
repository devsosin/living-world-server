#!/usr/bin/env bash
# 실호출로 AI 응답을 한 번 녹화한다 (D-115·D-117). 사람이 키를 붙여 직접 실행한다. 에이전트는 실행하지 않는다.
#
#   OPENAI_API_KEY=... ANTHROPIC_API_KEY=... GOOGLE_API_KEY=... \
#   AI_LLM_CONFIG=config/llm.toml scripts/ai-record.sh [분]
#
# 같은 시드·배율(e2e 서버와 같은 기본값)로 e2e 서버를 `record` 모드로 띄워 [분](기본 15)만큼 돌리고 끝낸다.
# 응답은 ai-snapshots/e2e/ 에 쌓인다 (키·헤더 값은 저장되지 않는다). 이후 `scripts/e2e-server.sh` 가 재생한다.
# 요청 해시에 프롬프트·모델이 들어가므로 프롬프트·모델을 바꾸면 다시 녹화한다.
set -euo pipefail
cd "$(dirname "$0")/.."

MINUTES=${1:-15}
[ -n "${AI_LLM_CONFIG:-}" ] && [ -f "$AI_LLM_CONFIG" ] || {
  echo "ai-record: AI_LLM_CONFIG 에 라우팅 파일을 준다 (config/llm.example.toml 을 복사해 모델 이름을 채운다)" >&2
  exit 1
}
have_key=0
for name in OPENAI_API_KEY ANTHROPIC_API_KEY GOOGLE_API_KEY; do
  [ -n "${!name:-}" ] && have_key=1
done
[ "$have_key" = 1 ] || { echo "ai-record: 공급자 키 환경변수(OPENAI_API_KEY·ANTHROPIC_API_KEY·GOOGLE_API_KEY)가 하나도 없다" >&2; exit 1; }

export E2E_SNAPSHOT_DIR=${E2E_SNAPSHOT_DIR:-ai-snapshots/e2e}
export E2E_RUN_SECS=$((MINUTES * 60))
exec scripts/e2e-server.sh record
