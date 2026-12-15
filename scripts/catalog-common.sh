#!/usr/bin/env bash
# catalog-*.sh 가 source 하는 공통 설정: DB 는 컨테이너 안의 psql·pg_dump 로 만난다 (db 포트는 호스트에 열지 않는다).
#   CATALOG_DB_CONTAINER  기본 living-world-test-db (8702 테스트 서버). 소유자의 8701(`living-world-play-*`)은 거부한다.
#   CATALOG_DB_USER / CATALOG_DB_NAME  기본 world / world
# shellcheck shell=bash

CONTAINER=${CATALOG_DB_CONTAINER:-living-world-test-db}
DB_USER=${CATALOG_DB_USER:-world}
DB_NAME_=${CATALOG_DB_NAME:-world}
SEED_DIR=catalog/seed

case $CONTAINER in
  living-world-play-*)
    echo "catalog: refusing $CONTAINER (owner's play server, refresh-only)" >&2
    exit 2
    ;;
esac

# psql: 인자는 그대로 넘긴다. 표준입력은 SQL.
db_psql() { docker exec -i "$CONTAINER" env PGTZ=UTC psql -U "$DB_USER" -d "$DB_NAME_" -X -q -v ON_ERROR_STOP=1 "$@"; }
db_pg_dump() { docker exec -i "$CONTAINER" pg_dump -U "$DB_USER" -d "$DB_NAME_" "$@"; }

# 저장소 루트에서 돌린다.
need_root() { [ -d "$SEED_DIR" ] || { echo "catalog: run from the repo root (no $SEED_DIR)" >&2; exit 1; }; }
