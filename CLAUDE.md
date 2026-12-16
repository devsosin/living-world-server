# living-world-server — Rust workspace for the "Living World" AI text RPG

Server side of a persistent shared world. Public, MIT. Skeleton stage: crates and apps exist, no game logic yet. Workspace context: this repo is `server/` in the Living World workspace; paths marked *(workspace)* are outside this repo.

## Stack

| Area | Choice |
|---|---|
| Language / toolchain | Rust (edition 2024, `rust-toolchain.toml`), host `cargo` |
| Shape | Cargo workspace, 4 deploy units (apps) + 5 lib crates |
| HTTP / DB (planned) | Axum + SQLx + PostgreSQL 16, SQLx migrations in root `migrations/` (not created yet) |
| AI / LLM | adapters in Rust (`ai-client`), no separate Python server; output is validated before use |
| Package names | `living-world-<crate>` for libs, app crates use their folder name |

## Structure

```text
Cargo.toml   # [workspace] members, [workspace.dependencies], [workspace.lints]
clippy.toml  # harness clippy settings
crates/      # libs
  domain/      # entities, world state, event types
  rules/       # combat, capture, movement, probability — pure, no I/O
  protocol/    # Command / Job / Result / Event contracts
  storage/     # DB, outbox, job queue (no DB code yet)
  ai-client/   # LLM API adapter, response schemas (no HTTP yet)
tools/       # dev tools (catalog-fmt: seed normaliser, catalog-apply: seed → DB, battle-bench: 전투 틱 성능 측정, ai-scenario: PHASE 3 엔진+워커 시나리오 시험)
catalog/seed/ # catalog source of truth, one JSON file per table (design/27)
apps/        # bins (one deploy unit each)
  world-engine/      # auth, world actors, resolution, state commits, API/WebSocket
  ai-worker/         # AI calls, narration/strategy generation
  sim-worker/        # large battles, regional simulation
  scheduler-worker/  # submits expired scheduled events as commands
scripts/verify.sh    # local merge gate
```

Dependency direction (lib crates point down, apps point at libs, never at each other):

- `domain` depends on no workspace crate.
- `rules` → `domain` only. **Pure**: no I/O, no clock, no randomness source of its own, so results are deterministic and testable.
- `protocol` → `domain` + `rules` (only to convert `rules::battle` types to wire types; no logic).
- **A bin crate never depends on another bin crate**; shared code moves into a lib crate (CLEAN_ARCHITECTURE §7).
- Storage and AI crates know no web framework (no Axum types); HTTP stays in `world-engine`.

Authority rules (specs: `docs/design/13-server-architecture.md`, `14-server-concurrency.md`, `15-data-and-contracts.md`, `07-ai-layers.md`, all *(workspace)*; change docs first, then code):

- **Only `world-engine` validates and commits authoritative state**, exactly once. `ai-worker`, `sim-worker` and `scheduler-worker` compute or propose and **submit results/commands** to it; they never write world state themselves.
- **AI only proposes**: parse into typed structures, validate against `rules` before commit. Never trust unvalidated AI output.
- Never edit an applied SQLx migration (sqlx rejects the checksum). Do not commit `target/`.

## Code rules

Code rules: harness `docs/rust/CODE_STYLE.md` and `CLEAN_ARCHITECTURE.md` (`docs/REPO_ARCHITECTURE.md` wins for layout, none exists yet). Follow them; do not restate them here.
Find before you create: constants, helpers and external clients live under fixed names — grep `crates/*/src/<domain>/constants.rs`, `src/constants.rs`, `src/support/`, `src/integrations/` (CLEAN_ARCHITECTURE §8).
Before a new feature or domain, look at an existing one of the same kind and follow its folder structure.

- Apps: thin `main.rs` (config, runtime, logging, shutdown), logic in `lib.rs` modules; config from environment variables, fail fast on missing keys; non-zero exit on failure (CLEAN_ARCHITECTURE §3 "Executable").
- Item order per CODE_STYLE §7 (`harness:code-order` skill): inner docs → `mod` → `use` → const/static → one block per type (definition → impl → trait impls → functions it calls) → `#[cfg(test)] mod tests` last. `use` at the top, no long paths in code, no glob imports.
- Lints: `[workspace.lints]` in `Cargo.toml` (harness `lints.toml` set, plus `unsafe_code = "forbid"`) and `clippy.toml`; every member has `[lints] workspace = true`. Library-only lints (`missing_docs`, `print_stdout` …) stay off until a crate becomes a published lib.
- Docs and comments in the code are Korean (existing skeleton); identifiers English.

## Branches

`develop` (default branch) ← work branches `<type>/<id>-<summary>`; PRs target `develop`. Release: PR `develop` → `deploy`, then PR `deploy` → `main` with no other changes. No GitHub Actions: CI is local only, deployment is out of scope.

## Checks

| Command | What |
|---|---|
| `scripts/verify.sh` | all of the below in order (incl. `cargo run -p catalog-fmt -- --check`); DB steps are skipped until `migrations/` exists; prints the PR body summary |
| `scripts/catalog-check.sh [--update]` | seed → fresh DB → dump must equal `catalog/catalog.dump.sql`; part of verify.sh DB step; `--update` after a seed change |
| `cargo fmt --all --check` | format |
| `cargo clippy --workspace --all-targets -- -D warnings` | lint |
| `cargo test --workspace` | tests |
| `harness:code-order` skill on `crates apps` | item order; a reorder is its own `style:` commit |

Every PR, the release PR into `deploy` included: `scripts/verify.sh` passes before opening it (re-run after each push) and its summary goes into the PR body. No CI runs on PRs.

Refactoring: clippy → find references → `ponytail:ponytail-audit` (Skill tool) → Graphify only if needed (output in `/tmp`).

## Issues

- Follow the `harness:github-issue` skill as-is; this repo's config is `.claude/github-issue.yml` (prefix `SRV`, base `develop`). Large work is an epic with sub-issues (`--parent`); one issue = one PR.
- Cross-repo work: an epic in the repo that owns most of it, with a sub-issue in each repo; link the `docs/design/…` file. Design changes get their docs sub-issue first.
- Labels, milestones and templates come from the config and the repo (`.github/` arrives with branch `chore/github-issue-setup`); no separate rule set here.
