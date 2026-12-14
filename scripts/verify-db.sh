#!/usr/bin/env bash
# DB 통합 시험만 돌린다: 일회용 PostgreSQL 16 컨테이너 → 마이그레이션 → `cargo test -- --ignored` → 컨테이너 제거.
# docker 가 필요하다. 전체 검증(fmt·clippy·test·order)은 scripts/verify.sh 이다 (docker 가 있으면 DB 시험도 포함).
set -euo pipefail
cd "$(dirname "$0")/.."
exec env VERIFY_DB=1 VERIFY_ONLY_DB=1 scripts/verify.sh
