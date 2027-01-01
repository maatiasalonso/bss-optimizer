# ADR 0004: Workspace monorepo and GPUI desktop studio

Status: accepted, 2026-12-31
Owner: the repository owner

## Context

`bss-optimizer` originally lived in a single Cargo package under `src/`, relying on module layout and code review to keep the domain layer pure and the CLI presentation layer decoupled from the solver and storage engine. Adding a macOS GPUI desktop GUI (`bss-studio`) inside that single package would pull Metal, Cocoa, and UI toolkit dependencies into every headless build and would break the headless `ubuntu-latest` CI workflow.

We also want compile-time enforcement of the domain and presentation crate boundaries without forcing headless Linux CI to install macOS GPU toolchains.

## Decision

The repository is structured as a 4-crate virtual Cargo workspace declared in root `Cargo.toml`:

| Crate | Path | Responsibility | Key dependency boundary |
|---|---|---|---|
| `bss-domain` | `crates/bss-domain` | Domain primitives, entities, sparse spatial structures, cells, and `find_constraint_violations` | Depends only on `serde` (for serialization traits); zero solver, database, CLI, or GUI dependencies |
| `bss-engine` | `crates/bss-engine` | Application use cases and port traits (`src/application/`), plus concrete adapters (`src/infrastructure/`) | Depends on `bss-domain`, `good_lp` (HiGHS), `rayon`, `rand`, `serde`, `serde_json`, `chrono`; `rusqlite` is optional behind the default-on `sqlite` feature |
| `bss-cli` | `crates/bss-cli` | CLI presentation (`clap`, `comfy-table`, `indicatif`), library re-exports, and integration/drift tests (`package.name = "bss-optimizer"`) | Depends on `bss-domain` and `bss-engine` (with default features) |
| `bss-studio` | `crates/bss-studio` | Desktop GUI shell targeting GPUI (`gpui` / `gpui-kit`) on macOS | Depends on `bss-domain` and `bss-engine` with `default-features = false` (omits `rusqlite`) when wired into the GUI |

### Architectural boundaries

- **Compile-time crate boundaries**: `bss-domain` cannot import `good_lp`, `rusqlite`, `clap`, or GUI crates; `bss-cli` and `bss-studio` are sibling presentation crates that cannot depend on each other.
- **Module-enforced boundary inside `bss-engine`**: `application -> infrastructure` isolation remains module-enforced inside `bss-engine` (`src/application/ports/` defines the port traits implemented by `src/infrastructure/`), avoiding circular dependencies or an extra port-only crate.
- **Optional SQLite feature**: `rusqlite` is gated behind the default-on `sqlite` Cargo feature on `bss-engine`. CLI and headless runs keep SQLite persistence enabled by default, while `bss-studio` can opt out via `default-features = false` without compiling bundled SQLite.

### Workspace lints and safety scope

- Root `Cargo.toml` defines `[workspace.package]`, `[workspace.lints.rust]`, and `[workspace.lints.clippy]`.
- Every workspace member in `crates/*/Cargo.toml` declares `[lints]` with `workspace = true`, enforced by Gate 2 (`every_workspace_member_inherits_workspace_lints` and `every_quoted_lint_block_equals_cargo_toml_lint_tables` in `crates/bss-cli/tests/docs_drift.rs`).
- `unsafe_code = "forbid"` applies to all workspace crates (`bss-domain`, `bss-engine`, `bss-cli`, `bss-studio`). External GUI, windowing, and Metal dependencies (`gpui`, `gpui-kit`, and their transitive platform crates) are outside the workspace lint tables and retain their own safety boundaries.

### CI boundary

- Root `Cargo.toml` sets `default-members = ["crates/bss-domain", "crates/bss-engine", "crates/bss-cli"]`.
- `.github/workflows/ci.yml` remains unchanged and headless on `ubuntu-latest`, running `cargo fmt --check`, `cargo check --verbose`, `cargo test --verbose`, `cargo clippy -- -D warnings`, and `cargo build --release --verbose` over `default-members`.
- Contributors on macOS verify the full workspace, including `bss-studio`, locally before merging:

```bash
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

### Local macOS MetalToolchain setup runbook

Building and running `bss-studio` with Metal shaders on macOS requires Xcode's Metal toolchain component. Verify and launch locally with:

```bash
xcodebuild -downloadComponent MetalToolchain
xcrun --sdk macosx metal --version
xcrun --sdk macosx --find metallib
cargo run -p bss-studio --release
```

### Operational boundaries

Both `bss-optimizer` (CLI) and `bss-studio` (desktop GUI) are offline local executables built and run on developer or researcher machines. Zero-downtime deployment, production telemetry, and 24/7 on-call are N/A; changes ship via pull request merge to `master` and local source builds.

### Reversibility and rollback

- **Pre-merge**: discard the feature branch before merging to `master`.
- **Post-merge**: remove `"crates/bss-studio"` from `members` in root `Cargo.toml` to detach the desktop crate without affecting `bss-domain`, `bss-engine`, or `bss-cli`, or run `git revert` on the workspace-split commits.

### Six-month ownership and decay risks

- **Ownership**: the repository owner maintains `bss-studio`, `gpui` / `gpui-kit` upgrades, and macOS Metal SDK compatibility.
- **Decay risks**:
  1. Linux CI (`ubuntu-latest`) skips `bss-studio` because it is outside `default-members`; GUI build regressions are caught only by local macOS `--workspace` runs.
  2. Xcode and macOS Metal SDK updates (`MetalToolchain` / `metallib`) can break local shader compilation until components are re-installed or toolchains are updated.
  3. Upstream `gpui` / `gpui-kit` API changes during dependency upgrades can require adapter updates in `bss-studio`.
  4. Changes to `benchmarks/paper-grid.json` schemas or `bss-domain` / `bss-engine` types require updating `bss-studio` state bindings in lockstep.

## Consequences

- Domain purity (`serde` only) and presentation separation (`bss-cli` vs `bss-studio`) are enforced by Cargo at compile time.
- Headless Linux CI (`ubuntu-latest`) remains fast and unchanged, while macOS contributors retain a documented local path for building and verifying `bss-studio`.
- Gate 2 in `crates/bss-cli/tests/docs_drift.rs` prevents any workspace crate from silently dropping `[lints]` inheritance (`workspace = true`).
