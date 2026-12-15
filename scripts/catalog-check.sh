#!/usr/bin/env bash
# 시드를 일회용 PostgreSQL 에 적용한 뒤 덤프가 커밋된 `catalog/catalog.dump.sql` 과 같은지, 복원이 `public` 을 건드리지 않는지 확인한다.
#   scripts/catalog-check.sh            확인 (다르면 실패)
#   scripts/catalog-check.sh --update   커밋할 덤프를 다시 만든다 (시드를 고친 PR 에서)
# scripts/verify.sh 가 DB 를 이미 띄웠으면 CATALOG_CHECK_CONTAINER 로 그 컨테이너(사용자 postgres, DB app)를 쓴다.
set -euo pipefail
cd "$(dirname "$0")/.."
update=0
[ "${1:-}" = "--update" ] && update=1

TMP=$(mktemp -d)
own=""
cleanup() {
  [ -n "$own" ] && docker rm -f "$own" >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap cleanup EXIT

if [ -n "${CATALOG_CHECK_CONTAINER:-}" ]; then
  container=$CATALOG_CHECK_CONTAINER
else
  own="catalog-check-$$-$RANDOM"
  container=$own
  docker run -d --rm --name "$own" -e POSTGRES_USER=postgres -e POSTGRES_PASSWORD=postgres -e POSTGRES_DB=app postgres:16 >/dev/null
  for i in $(seq 1 60); do
    docker exec "$own" pg_isready -q -h 127.0.0.1 -U postgres -d app && break
    [ "$i" = 60 ] && { echo "catalog-check: PostgreSQL did not become ready" >&2; exit 1; }
    sleep 1
  done
  for f in migrations/*.sql; do
    docker exec -i "$own" psql -U postgres -d app -q -v ON_ERROR_STOP=1 -1 < "$f"
  done
fi

export CATALOG_DB_CONTAINER=$container CATALOG_DB_USER=postgres CATALOG_DB_NAME=app
ip=$(docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}} {{end}}' "$container" | awk '{print $1}')
DATABASE_URL="postgres://postgres:postgres@$ip:5432/app" cargo run -q -p catalog-apply
scripts/catalog-dump.sh -o "$TMP/dump.sql"

# 복원은 catalog 만 바꾼다: public 에 둔 표가 그대로이고, 복원 뒤 다시 덤프하면 같다.
docker exec -i "$container" psql -U postgres -d app -q -c "create table public.catalog_check_probe(n int); insert into public.catalog_check_probe values (1), (2), (3);"
scripts/catalog-restore.sh "$TMP/dump.sql"
rows=$(docker exec "$container" psql -U postgres -d app -At -c "select count(*) from public.catalog_check_probe")
[ "$rows" = 3 ] || { echo "catalog-check: restore changed public (probe rows: $rows)" >&2; exit 1; }
scripts/catalog-dump.sh -o "$TMP/dump2.sql"
cmp -s "$TMP/dump.sql" "$TMP/dump2.sql" || { echo "catalog-check: dump after restore differs" >&2; exit 1; }
docker exec "$container" psql -U postgres -d app -q -c "drop table public.catalog_check_probe"

if [ "$update" = 1 ]; then
  cp "$TMP/dump.sql" catalog/catalog.dump.sql
  echo "catalog-check: updated catalog/catalog.dump.sql"
elif ! diff -u catalog/catalog.dump.sql "$TMP/dump.sql" > "$TMP/diff.txt"; then
  head -40 "$TMP/diff.txt" >&2
  echo "catalog-check: committed dump differs from the seed applied to a fresh DB — run scripts/catalog-check.sh --update and commit" >&2
  exit 1
else
  echo "catalog-check: committed dump matches the seed"
fi
