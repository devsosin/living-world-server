#!/usr/bin/env bash
# Local verify for a Rust service — the merge gate for every PR, release PRs (develop → deploy) included.
# GitHub runs no checks on PRs (rust-ci.yml is manual only), so this script is what a PR is merged on.
# Copy to scripts/verify.sh (chmod +x, LF line endings) and run it from the repo root: scripts/verify.sh
#
# Runs the checks of rust-ci.yml in the same order, plus `cargo sqlx prepare --check`:
#   fmt → clippy → test → schema → DB tests → sqlx prepare --check → item order
# Stops at the first failure and names the step. On success prints a summary for the PR body ("## 검증").
# Keep the settings below and the schema() step in step with .github/workflows/rust.yml.
#
# DB (repos with migrations/): a fresh PostgreSQL 16 container per run, removed on exit, never a shared DB.
# It is reached on its published 127.0.0.1 port, else on the container IP — inside an agent container the
# docker host's published ports are not reachable (Docker runs behind a proxy), the container IP is.
# Needs: cargo (rustfmt, clippy), node 18+, and for the DB part docker; sqlx-cli is installed when missing.
#
# Environment (all optional):
#   HARNESS_DIR   harness checkout (or its plugins/harness) to take the code-order script from
#   HARNESS_REF   harness ref to download the script from when no local copy is found (default main)
#   VERIFY_DB     auto (default: on when migrations/ exists and docker works, else skipped with a message) | 1 | 0
#   VERIFY_ONLY_DB  1 = run only the DB steps (scripts/verify-db.sh sets it): fresh PostgreSQL, schema, `--ignored` tests
set -euo pipefail
SKIPPED_DB=0

# ---------- Repo settings ----------
WORKSPACE=(--workspace)          # also fine for a single crate
MIGRATIONS=migrations             # no migrations/ yet, so the DB steps are skipped (VERIFY_DB=auto)
PG_IMAGE=postgres:16
SQLX_CLI_VERSION=0.9.0
ORDER_PATHS=(crates apps tools)       # workspace: members live under crates/ and apps/ (no root src/)

# Schema the DB tests need — same as the "Schema" step in rust.yml (baseline + migrations in file order).
schema() {
  local f
  for f in "$MIGRATIONS"/*.sql; do
    docker exec -i "$DB_NAME" psql -U postgres -d app -q -v ON_ERROR_STOP=1 -1 < "$f"
  done
}

# ---------- Runner ----------
SUMMARY=()
TMP=$(mktemp -d)
DB_NAME=""

cleanup() {
  if [ -n "$DB_NAME" ]; then docker rm -f "$DB_NAME" >/dev/null 2>&1 || true; fi
  rm -rf "$TMP"
}
trap cleanup EXIT

# step <name> <command...>: runs it, keeps its output in $TMP/last.log, stops the script on failure.
step() {
  local name=$1 start=$SECONDS
  shift
  echo
  echo "==> $name: $*"
  if ! "$@" 2>&1 | tee "$TMP/last.log"; then
    echo
    echo "verify: FAILED at step \"$name\"" >&2
    exit 1
  fi
  STEP_SECS=$((SECONDS - start))
}

# Sums `test result:` lines of the last step: "<passed> passed, <ignored> ignored".
test_counts() {
  awk '/^test result:/ {
         for (i = 1; i <= NF; i++) { if ($(i+1) ~ /^passed/) p += $i; if ($(i+1) ~ /^ignored/) g += $i }
       } END { printf "%d passed, %d ignored", p, g }' "$TMP/last.log"
}

add() { SUMMARY+=("- \`$1\` — $2 (${STEP_SECS}s)"); }

# The code-order script: HARNESS_DIR → installed harness plugin → download from devsosin/harness.
find_order_script() {
  local rel=skills/code-order/scripts/rust.mjs c
  if [ -n "${HARNESS_DIR:-}" ]; then
    for c in "$HARNESS_DIR/plugins/harness/$rel" "$HARNESS_DIR/$rel"; do
      [ -f "$c" ] && { echo "$c"; return; }
    done
  fi
  local claude=${CLAUDE_CONFIG_DIR:-$HOME/.claude}/plugins
  c=$(ls -d "$claude"/cache/devsosin-harness/harness/*/"$rel" 2>/dev/null | sort -V | tail -n 1 || true)
  [ -z "$c" ] && [ -f "$claude/marketplaces/devsosin-harness/plugins/harness/$rel" ] &&
    c="$claude/marketplaces/devsosin-harness/plugins/harness/$rel"
  if [ -n "$c" ]; then echo "$c"; return; fi
  local ref=${HARNESS_REF:-main}
  curl -fsSL "https://raw.githubusercontent.com/devsosin/harness/$ref/plugins/harness/$rel" -o "$TMP/rust.mjs"
  echo "$TMP/rust.mjs"
}

start_db() {
  DB_NAME="verify-pg-$$-$RANDOM"
  docker run -d --rm --name "$DB_NAME" -p 127.0.0.1::5432 \
    -e POSTGRES_USER=postgres -e POSTGRES_PASSWORD=postgres -e POSTGRES_DB=app "$PG_IMAGE" >/dev/null
}

# Waits for the DB (TCP inside the container: up only after initdb), then picks an address this shell reaches.
wait_db() {
  local i port ip
  for i in $(seq 1 60); do
    docker exec "$DB_NAME" pg_isready -q -h 127.0.0.1 -U postgres -d app && break
    [ "$i" = 60 ] && { echo "PostgreSQL did not become ready" >&2; return 1; }
    sleep 1
  done
  port=$(docker port "$DB_NAME" 5432/tcp | head -n 1 | sed 's/.*://')
  ip=$(docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}} {{end}}' "$DB_NAME" | awk '{print $1}')
  for addr in "127.0.0.1:$port" "$ip:5432"; do
    if timeout 3 bash -c ": > /dev/tcp/${addr%:*}/${addr#*:}" 2>/dev/null; then
      export DATABASE_URL="postgres://postgres:postgres@$addr/app"
      echo "DB at $addr"
      return
    fi
  done
  echo "DB container $DB_NAME is not reachable on 127.0.0.1:$port or $ip:5432" >&2
  return 1
}

[ -f Cargo.toml ] || { echo "run from the repo root (no Cargo.toml here)" >&2; exit 1; }

docker_ok() { command -v docker >/dev/null 2>&1 && docker info >/dev/null 2>&1; }

case ${VERIFY_DB:-auto} in
  auto)
    USE_DB=0
    if [ -d "$MIGRATIONS" ]; then
      if docker_ok; then
        USE_DB=1
      else
        echo "verify: SKIPPING DB integration tests - docker is not available (run scripts/verify-db.sh where it is)" >&2
        SKIPPED_DB=1
      fi
    fi
    ;;
  *) USE_DB=$VERIFY_DB ;;
esac
if [ "$USE_DB" = 1 ] && ! docker_ok; then
  echo "verify: DB tests need docker, which is not available" >&2
  exit 1
fi
# Queries are runtime-checked (no query! macros), so `cargo sqlx prepare` only runs when a .sqlx/ cache exists.
USE_SQLX=0
[ -d .sqlx ] && USE_SQLX=1

if [ ${#ORDER_PATHS[@]} -eq 0 ]; then
  for d in src tests examples benches; do [ -d "$d" ] && ORDER_PATHS+=("$d"); done
fi

if [ "$USE_DB" = 1 ]; then
  # Start early so PostgreSQL boots while fmt and clippy run. Builds read .sqlx/, as in CI.
  start_db || { echo "verify: FAILED at step \"Start DB\" (docker run $PG_IMAGE)" >&2; exit 1; }
  export SQLX_OFFLINE=true
fi

if [ "${VERIFY_ONLY_DB:-0}" != 1 ]; then
  step "Format" cargo fmt --all --check
  add "cargo fmt --all --check" ok

  step "Clippy" cargo clippy "${WORKSPACE[@]}" --all-targets -- -D warnings
  add "cargo clippy ${WORKSPACE[*]} --all-targets -- -D warnings" ok

  step "Catalog seed format" cargo run -q -p catalog-fmt -- --check
  add "catalog-fmt --check (catalog/seed)" ok
fi

# #[sqlx::test] tests run in the plain `cargo test` and need DATABASE_URL, as in CI.
# Not through step(): wait_db exports DATABASE_URL, and step() runs its command in a pipeline (subshell).
if [ "$USE_DB" = 1 ]; then
  echo
  echo "==> Start DB ($PG_IMAGE)"
  wait_db || { echo "verify: FAILED at step \"Start DB\"" >&2; exit 1; }
fi

if [ "${VERIFY_ONLY_DB:-0}" != 1 ]; then
  step "Test" cargo test "${WORKSPACE[@]}"
  add "cargo test ${WORKSPACE[*]}" "$(test_counts)"
fi

if [ "$USE_DB" = 1 ]; then
  step "Schema" schema
  add "schema: $MIGRATIONS/*.sql on fresh $PG_IMAGE" ok

  step "DB tests" cargo test "${WORKSPACE[@]}" -- --ignored --test-threads=1
  add "cargo test ${WORKSPACE[*]} -- --ignored --test-threads=1" "$(test_counts)"

  step "Catalog dump" env CATALOG_CHECK_CONTAINER="$DB_NAME" scripts/catalog-check.sh
  add "scripts/catalog-check.sh (seed applied to $PG_IMAGE → dump = catalog/catalog.dump.sql, restore keeps public)" ok

  if [ "$USE_SQLX" = 1 ]; then
    if ! cargo sqlx --version >/dev/null 2>&1; then
      step "Install sqlx-cli $SQLX_CLI_VERSION" cargo install sqlx-cli --version "$SQLX_CLI_VERSION" --locked \
        --no-default-features --features postgres,rustls
    fi
    step "sqlx prepare --check" env SQLX_OFFLINE=false cargo sqlx prepare "${WORKSPACE[@]}" --check -- --all-targets
    add "cargo sqlx prepare ${WORKSPACE[*]} --check -- --all-targets" ok
  fi
fi

if [ "${VERIFY_ONLY_DB:-0}" = 1 ]; then
  echo
  echo "verify-db: DB steps passed"
  printf '  %s\n' "${SUMMARY[@]}"
  exit 0
fi

ORDER_SCRIPT=$(find_order_script) || { echo "verify: FAILED at step \"Item order\" (code-order script not found)" >&2; exit 1; }
case $ORDER_SCRIPT in
  "$TMP"/*) ORDER_SRC="devsosin/harness@${HARNESS_REF:-main}" ;;
  "${HARNESS_DIR:-//none}"/*) ORDER_SRC="HARNESS_DIR" ;;
  *) ORDER_SRC="local plugin" ;;
esac
step "Item order" node "$ORDER_SCRIPT" "${ORDER_PATHS[@]}"
add "code-order rust.mjs ${ORDER_PATHS[*]} ($ORDER_SRC)" ok
[ "${SKIPPED_DB:-0}" = 1 ] && add "DB integration tests" "SKIPPED (docker unavailable; run scripts/verify-db.sh)"

tree=$(git rev-parse 'HEAD^{tree}')
dirty=""
[ -n "$(git status --porcelain)" ] && dirty=" + uncommitted changes (commit and re-run before the PR)"

echo
echo "verify: all checks passed"
echo
echo "---- PR body (## 검증) ----"
echo "- \`scripts/verify.sh\` — passed on tree \`${tree:0:12}\` (commit \`$(git rev-parse --short HEAD)\`$dirty), $(rustc --version | cut -d' ' -f1-2)"
printf '  %s\n' "${SUMMARY[@]}"
