# living-world-server

Rust Cargo workspace for the "Living World" AI text RPG server. Public, MIT. Skeleton only (no game logic yet) — it lives on branch `agent/261211-161210` until merged into `develop`.

## Layout (from the skeleton)

```text
Cargo.toml            # workspace, edition 2024, shared lints (unsafe forbidden)
rust-toolchain.toml
crates/
├── domain/     # entities, world state, event types
├── rules/      # combat, capture, movement, probability — pure, no I/O
├── protocol/   # Command / Job / Result / Event types
├── storage/    # DB, outbox, job queue (no DB code yet)
└── ai-client/  # LLM API adapter, response schemas (no HTTP yet)
apps/
├── world-engine/      # auth, world actors, resolution, state commits, API/WebSocket — only bin that commits authoritative state
├── ai-worker/         # AI calls, narration/strategy generation
├── sim-worker/        # large battles, regional simulation
└── scheduler-worker/  # submits expired scheduled events as commands
```

Package names are `living-world-<crate>`. Dependency direction: `rules`/`protocol` → `domain`; `storage`/`ai-client` → `domain` + `protocol`; apps → what they need.

## Rules

- **Server is authoritative; AI only proposes.** Workers compute/propose and submit to `world-engine`, which validates and commits exactly once. Never commit state from workers or trust AI output unvalidated.
- Specs live in `../docs/design/` (relative to the workspace): `13-server-architecture.md`, `14-server-concurrency.md`, `15-data-and-contracts.md`, `07-ai-layers.md`. Change the docs first, then code.
- `rules` stays pure (no I/O) so it is deterministic and testable.
- Stack for new work: Axum + SQLx + PostgreSQL; AI/LLM calls are adapters in Rust (no separate Python server). Never edit applied migrations (sqlx rejects the checksum).
- Do not commit `target/`.

## Commands

Host has `cargo`. Run from the repo root:

```sh
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
scripts/verify.sh   # (planned) runs the three above; CI is local, no GitHub Actions
```

(not verified: cargo commands were not run in this task; the skeleton is not on this branch.)

## Workflow

- Branch flow: feature branch → PR to `develop` → `develop` → `deploy` → `main` via PRs. Never commit to `develop`, `deploy` or `main` directly; no force-push.
- Run `scripts/verify.sh` (or the commands above) before opening a PR.
- Deployment is out of scope for now.

## Issues

- File issues here with `harness:github-issue` (config `.claude/github-issue.yml`, prefix SRV); one issue = one PR; larger work = epic + sub-issues. PR title = issue title, `Closes #N`.
- Labels: one `type:`, `area:`, `priority:` P0–P2, `status:` needs-decision / blocked. Milestones `PHASE 0`–`PHASE 4` (from `docs/design/17-mvp-roadmap.md`).
- Cross-repo work: one issue per repo, linked both ways, each linking the `docs/design/…` file. Templates arrive with branch `chore/github-issue-setup`.
