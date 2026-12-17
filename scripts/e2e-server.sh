#!/usr/bin/env bash
# 실서버 e2e 용 서버 한 벌: 일회용 PostgreSQL + world-engine + ai-worker + scheduler-worker 를 고배속으로 띄운다 (SRV-169).
# 클라이언트 e2e(client#78)가 이 서버에 붙는다. Ctrl-C(또는 E2E_RUN_SECS 경과)로 모두 내리고 컨테이너를 지운다.
#
#   scripts/e2e-server.sh [replay|mock|record]      (기본 replay)
#
# 환경변수 (모두 선택):
#   E2E_PORT          엔진 포트. 기본 8710. 8701(소유자 서버)은 거부, 8702(play-test)는 비어 있을 때만 허용.
#   E2E_TIME_SCALE    시간 배율. 기본 2000, 허용 1000~3000.
#   E2E_SEED          월드 시드. 기본 7 (같은 시드·배율이면 재생 스냅샷이 잘 맞는다).
#   E2E_SNAPSHOT_DIR  재생·녹화 폴더. 기본 ai-snapshots/e2e.
#   E2E_CHIEFS        AI Chief 를 켤 세력(쉼표). 기본 redfang_orcs,arden_kingdom.
#   E2E_RUN_SECS      이만큼 지나면 스스로 끝낸다 (기본 없음, 녹화는 ai-record.sh 가 정한다).
#   E2E_PROFILE       debug(기본) | release
# replay 인데 폴더가 비어 있거나 없으면 mock 으로 내려서 띄운다 (E2E_STRICT=1 이면 실패). 스냅샷에 없는 요청은 AI 장애와
# 같아서 템플릿으로 진행한다 (멈추지 않는다).
# record 는 사람이 키를 붙여 쓴다: scripts/ai-record.sh 를 쓴다 (AI_LLM_CONFIG 와 공급자 키 환경변수가 필요).
set -euo pipefail
cd "$(dirname "$0")/.."

MODE=${1:-replay}
PORT=${E2E_PORT:-8710}
SCALE=${E2E_TIME_SCALE:-2000}
SEED=${E2E_SEED:-7}
SNAP=${E2E_SNAPSHOT_DIR:-ai-snapshots/e2e}
CHIEFS=${E2E_CHIEFS:-redfang_orcs,arden_kingdom}
PROFILE=${E2E_PROFILE:-debug}
RUN_SECS=${E2E_RUN_SECS:-}
PG_IMAGE=postgres:16
DB_NAME="lw-e2e-$$"
TMP=$(mktemp -d)
PIDS=()

die() { echo "e2e-server: $*" >&2; exit 1; }

case "$MODE" in replay|mock|record) ;; *) die "모드는 replay|mock|record 중 하나다 (받은 값: $MODE)" ;; esac
[ "$PORT" != 8701 ] || die "8701 은 소유자의 실제 서버다. 다른 포트를 쓴다."
if [ "$PORT" = 8702 ] && (exec 3<>/dev/tcp/127.0.0.1/8702) 2>/dev/null; then
  die "8702(play-test)가 이미 쓰이고 있다. 기본 포트 8710 을 쓴다."
fi
if (exec 3<>/dev/tcp/127.0.0.1/"$PORT") 2>/dev/null; then die "포트 $PORT 가 이미 쓰이고 있다 (E2E_PORT 로 바꾼다)."; fi
awk -v s="$SCALE" 'BEGIN { exit !(s >= 1000 && s <= 3000) }' || die "E2E_TIME_SCALE 은 1000~3000 이어야 한다 (받은 값: $SCALE)"
command -v docker >/dev/null || die "docker 가 필요하다 (일회용 PostgreSQL)"

if [ "$MODE" = replay ]; then
  if [ ! -d "$SNAP" ] || [ -z "$(find "$SNAP" -type f ! -name .gitkeep 2>/dev/null | head -n1)" ]; then
    [ "${E2E_STRICT:-0}" != 1 ] || die "재생 스냅샷이 없다: $SNAP (녹화는 docs/ai-record-replay.md)"
    echo "e2e-server: 스냅샷이 없어($SNAP) mock 모드로 띄운다." >&2
    MODE=mock
  fi
fi
if [ "$MODE" = record ]; then
  [ -n "${AI_LLM_CONFIG:-}" ] && [ -f "$AI_LLM_CONFIG" ] || die "record 는 AI_LLM_CONFIG(라우팅 파일)가 필요하다"
  mkdir -p "$SNAP"
fi

# 종료 정리 (SRV-439): EXIT·INT·TERM 어디서든 한 번만 돈다. 자식(엔진·워커·sleep)을 TERM 으로 내리고, 남으면 KILL 하며,
# DB 컨테이너를 지운다. 전경 sleep 은 trap 을 늦추므로 아래에서 sleep 도 백그라운드 + wait 로 둔다.
cleaning=0
cleanup() {
  [ "$cleaning" = 0 ] || return 0
  cleaning=1
  trap '' INT TERM
  local pid alive
  for pid in "${PIDS[@]:-}"; do [ -n "$pid" ] && kill "$pid" 2>/dev/null || true; done
  for _ in $(seq 1 50); do
    alive=0
    for pid in "${PIDS[@]:-}"; do [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null && alive=1; done
    [ "$alive" = 0 ] && break
    sleep 0.1
  done
  for pid in "${PIDS[@]:-}"; do [ -n "$pid" ] && kill -9 "$pid" 2>/dev/null || true; done
  wait 2>/dev/null || true
  docker rm -f "$DB_NAME" >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap cleanup EXIT
trap 'cleanup; exit 130' INT
trap 'cleanup; exit 143' TERM

flag=()
[ "$PROFILE" = release ] && flag=(--release)
echo "e2e-server: 빌드 ($PROFILE)"
cargo build "${flag[@]}" -p world-engine -p ai-worker -p scheduler-worker >&2
BIN=target/$PROFILE

docker run -d --name "$DB_NAME" -e POSTGRES_USER=lw -e POSTGRES_PASSWORD=lw_e2e -e POSTGRES_DB=lw -p 127.0.0.1::5432 "$PG_IMAGE" >/dev/null
# 이미지 초기화용 임시 서버는 소켓으로만 받고 곧 재시작한다: TCP 로 낸 쿼리가 연속 두 번 성공해야 준비된 것으로 본다.
ready=0
for _ in $(seq 1 90); do
  if docker exec "$DB_NAME" psql -h 127.0.0.1 -U lw -d lw -tAc 'SELECT 1' >/dev/null 2>&1; then
    ready=$((ready + 1))
    [ "$ready" -ge 2 ] && break
  else
    ready=0
  fi
  sleep 1
done
[ "$ready" -ge 2 ] || die "PostgreSQL 이 뜨지 않았다"
# 에이전트 컨테이너 안에서는 게시된 포트에 닿지 않는다: 컨테이너 IP 를 먼저 보고, 안 되면 게시 포트로 간다.
HOST=$(docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' "$DB_NAME")
DB_PORT=5432
if ! (exec 3<>/dev/tcp/"$HOST"/5432) 2>/dev/null; then
  HOST=127.0.0.1
  DB_PORT=$(docker port "$DB_NAME" 5432/tcp | head -n1 | sed 's/.*://')
fi
export DATABASE_URL="postgres://lw:lw_e2e@$HOST:$DB_PORT/lw"

export AI_MODE=$MODE
case "$MODE" in replay|record) export LLM_REPLAY_DIR=$SNAP ;; esac
export AI_CHIEF_FACTIONS=$CHIEFS

WORLD_ENGINE_ADDR="127.0.0.1:$PORT" WORLD_ENGINE_TIME_SCALE=$SCALE WORLD_ENGINE_SEED=$SEED SCHEDULER_MODE=external \
  RUST_LOG=${RUST_LOG:-info} "$BIN/world-engine" >"$TMP/engine.log" 2>&1 &
PIDS+=($!)
SCHEDULER_TICK_MS=1000 RUST_LOG=${RUST_LOG:-info} "$BIN/scheduler-worker" >"$TMP/scheduler.log" 2>&1 &
PIDS+=($!)
RUST_LOG=${RUST_LOG:-info} "$BIN/ai-worker" >"$TMP/ai-worker.log" 2>&1 &
PIDS+=($!)

for _ in $(seq 1 60); do
  curl -fsS "http://127.0.0.1:$PORT/health" >/dev/null 2>&1 && break
  kill -0 "${PIDS[0]}" 2>/dev/null || { cat "$TMP/engine.log" >&2; die "엔진이 시작하지 못했다"; }
  sleep 1
done
curl -fsS "http://127.0.0.1:$PORT/health" >/dev/null || { cat "$TMP/engine.log" >&2; die "엔진 /health 가 응답하지 않는다"; }

echo "e2e-server: 준비됨 — http://127.0.0.1:$PORT (AI_MODE=$MODE, ${SCALE}배, 시드 $SEED). 끝내려면 Ctrl-C."
echo "e2e-server: 로그는 $TMP/*.log (종료하면 지워진다)"
if [ -n "$RUN_SECS" ]; then
  sleep "$RUN_SECS" &
  PIDS+=($!)
  wait $!
else
  wait "${PIDS[0]}"
fi
