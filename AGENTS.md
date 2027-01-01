# AGENTS.md — Agent & LLM Contributor Guidelines

This document provides instructions, operational rules, and architectural invariants for autonomous AI coding agents (and human contributors) working in the `bss-optimizer` repository.

---

## 1. Project Mission & Identity

`bss-optimizer` is an Operations Research tool written in **Rust**. It solves the districting and hub-location problem for bicycle-sharing systems on the instances of the paper below, including the **Mexico City ECOBICI** instance with 452 stations. It does not do routing or rebalancing. Terms are defined in `CONTEXT.md`.

The project reimplements the method of **Cabrera-Guerrero et al. (2022)** (*Mathematics* 10(22), 4175) with the open-source HiGHS solver and Rayon. It deviates from the paper in documented ways (`docs/adr/0002-deviations-from-the-paper.md`). Do not state speed or quality comparisons against the paper: the measured numbers and their limits are in `README.md` and `benchmarks/paper-grid.json`.

---

## 2. Fundamental Architectural Invariants (Non-Negotiable)

When proposing or writing code, every AI agent MUST preserve the following architecture:

### A. Hexagonal Architecture (Ports & Adapters)
* **Domain Layer (`crates/bss-domain/`)**: Pure domain logic and entities. Depends only on `serde` for serialization traits; **zero dependencies** on solver, I/O, database drivers, GUI, or CLI libraries.
* **Application Layer (`crates/bss-engine/src/application/`)**: Use cases and decoupled port interfaces (`ports/`). All coordination passes through `AssignmentSolverPort`, `SpatialClustererPort`, `CellLayoutPort`, and `RunRepositoryPort`.
* **Infrastructure Layer (`crates/bss-engine/src/infrastructure/`)**: Concrete technological adapters (HiGHS solver adapter, Balanced K-Means, SQLite repository behind the default-on `sqlite` feature, GeoJSON exporter).
* **Presentation Layer (`crates/bss-cli/src/presentation/` and `crates/bss-studio/`)**: CLI commands (`clap`) and terminal visualizations (`comfy-table`, `indicatif`) in `bss-cli`; macOS GPUI desktop shell in `bss-studio`.

```
Presentation (`bss-cli` / `bss-studio`)
       │
       ▼
Application (`bss-engine`)  ──►  Ports (`application/ports/`)
       │                                  ▲
       ▼                                  │
Domain (`bss-domain`)       Infrastructure (`bss-engine`)
```

### B. Strict Project Governance
The following workspace lints in `Cargo.toml` are strictly enforced by the compiler and inherited by every `crates/*/Cargo.toml` member via `[lints]` with `workspace = true`:
```toml
[workspace.lints.rust]
unsafe_code = "forbid"
missing_debug_implementations = "warn"
unused_variables = "deny"
dead_code = "deny"
unreachable_code = "deny"
unused_must_use = "deny"

[workspace.lints.clippy]
correctness = { level = "deny", priority = -1 }
pedantic = { level = "warn", priority = -1 }
# Result- and panic-doc sections would restate the error enums for every port method.
missing_errors_doc = "allow"
missing_panics_doc = "allow"
suspicious = { level = "warn", priority = -1 }
complexity = { level = "warn", priority = -1 }
perf = { level = "warn", priority = -1 }
style = { level = "warn", priority = -1 }
```
CI also runs `cargo clippy -- -D warnings`.
* **NEVER** use `unsafe` code under any circumstances inside workspace crates.
* **NEVER** leave dead code, unused imports, or unhandled compiler warnings.
* Always run `cargo check` and `cargo test` before submitting changes (and `cargo clippy --workspace --all-targets -- -D warnings` / `cargo test --workspace` on macOS when touching `bss-studio`).

---

## 3. Domain Rules & Primitive Types

To prevent the "Primitive Obsession" code smell, the codebase uses strongly-typed domain primitives:

| Domain Type | Inner Type | Semantics & Rules |
|---|---|---|
| `StationIndex` | `usize` | 0-based internal vector index ($0 \le i < 452$). Used for array lookups and matrices. |
| `StationId` | `usize` | 1-based real-world ECOBICI station ID ($1 \le \text{id} \le 452$). Used for receipts, UI, and GeoJSON. |
| `Meters` | `u32` | Metric distance. Cannot be confused with counts or floats. |
| `NetFlow` | `i32` | Station net bike flow ($\text{inflow} - \text{outflow}$). Formatted with sign indicators (`+12`, `-45`). |
| `PriorityTier` | `enum` | Criticality tier (Tier1 through Tier4). |
| `ReachabilityMap` | Sparse Map | Pre-indexes which stations are within $d_{\max}$ for each station. |
| `PriorityBuckets` | Sparse Buckets | Pre-indexes station indices by priority tier for $O(1)$ constraint construction. |
| `CellIndex` | `usize` | 0-based index of a grid cell ($0 \le c < K$). Cannot be confused with a station index. |
| `CellNeighborhood` | Partition + flags | The grid cells of the paper: the cell of each station and which cells are neighbours. |

### Forbidden Patterns
* ❌ **DO NOT** use 3-level dense nested loops (`for l in ... for k in ... for i in ...`). Always use `ReachabilityMap` and `PriorityBuckets`.
* ❌ **DO NOT** hardcode $K=15$ districts anywhere in the logic. Always use dynamic $K$.
* ❌ **DO NOT** allocate full $N \times N$ dense decision matrices inside inner optimization loops.
* ❌ **DO NOT** import `rusqlite` or `good_lp` into `crates/bss-domain/` or `crates/bss-engine/src/application/`.

---

## 4. Standard Commands Cheatsheet

Always use these exact shell commands in your verification steps:

```bash
# Check compilation without warnings
cargo check

# Run all automated integration tests
cargo test

# Build optimized release binary
cargo build --release

# Launch GPUI desktop studio on macOS (requires Xcode MetalToolchain: xcodebuild -downloadComponent MetalToolchain)
cargo run -p bss-studio --release

# Check all workspace crates including bss-studio (macOS)
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Run single optimization (e.g., K=12, 30 iterations)
./target/release/bss-optimizer run -k 12 --iterations 30 --method balanced

# Run parametric fleet sweep across multiple K values
./target/release/bss-optimizer sweep -k 8,10,12,15,18 --iterations 20

# Re-render the README table from the stored grid (no solver runs)
cargo run --release -- paper-grid --from-file --update-readme

# Re-measure the whole paper grid, overwrite benchmarks/paper-grid.json and
# rewrite the README table. Slow; only the repository owner runs it (see CONTRIBUTING.md)
./target/release/bss-optimizer paper-grid --update-readme

# Run historical analytics & strategic hubs report
./target/release/bss-optimizer analyze

# List past runs in SQLite
./target/release/bss-optimizer list

# Run comparative benchmark across algorithms
./target/release/bss-optimizer benchmark --runs 3 --iterations 20
```

---

## 5. Adding New Capabilities (Extension Guide)

### Adding a New Spatial Clustering Strategy
1. Implement the `SpatialClustererPort` trait in `crates/bss-engine/src/infrastructure/clustering/`:
   ```rust
   pub trait SpatialClustererPort: Send + Sync {
       fn algorithm_name(&self) -> &'static str;
       fn partition(&self, stations: &[Station], k: usize, seed: u64) -> Vec<Vec<StationIndex>>;
   }
   ```
2. Register the new strategy in `MethodArg` in `crates/bss-cli/src/presentation/cli.rs`.
3. Inject the new adapter in `crates/bss-cli/src/main.rs`.

### Adding a New Assignment Solver
1. Implement the `AssignmentSolverPort` trait in `crates/bss-engine/src/infrastructure/solver/`:
   ```rust
   pub trait AssignmentSolverPort: Send + Sync {
       fn solve(
           &self,
           hubs: &[StationIndex],
           balance_ratio: f64,
           priority_tolerance: i32,
           all_priorities: bool,
       ) -> Option<DistrictingSolution>;

       /// Solves so far that stopped at a time limit and returned their incumbent; a solver without a time limit has none.
       fn time_limited_solve_count(&self) -> usize {
           0
       }
   }
   ```
   `time_limited_solve_count` has a default body, so a solver without a time limit need not implement it. The constraint checker `find_constraint_violations` (`crates/bss-domain/src/constraints.rs`) is independent of the solver: it decides feasibility from the districts alone.
2. Solvers MUST be thread-safe (`Send + Sync`) to allow parallel evaluations in Rayon.

---

## 6. Git Hygiene for Agents
* **Do NOT commit** `districting.db` or individual `receipts/receipt_run_*.json` files. These are local runtime artifacts.
* Keep commit messages conventional: `feat: ...`, `fix: ...`, `docs: ...`, `refactor: ...`, `test: ...`.
* Preserve all existing comments, docstrings, and architectural boundaries.

---

## 7. Numbers in the docs
* Every number in `README.md`, `ARCHITECTURE.md` and this file must be in `benchmarks/paper-grid.json` or in the paper's tables, with its source named. A paper number that was not extracted reads "not extracted".
* Do not add speedup multipliers or superlatives. The README table between the `paper-grid:start` and `paper-grid:end` markers is written by `paper-grid --update-readme`, never by hand.
