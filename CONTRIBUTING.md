# Contributing to BSS Districting Optimizer

Contributions are welcome. **BSS Districting Optimizer** is an open-source districting and hub-location tool for bike-sharing networks, written in Rust with a hexagonal architecture. It does not do routing or rebalancing. Terms are defined in [CONTEXT.md](CONTEXT.md).

Whether you are fixing a bug, adding a heuristic, improving spatial clustering, or expanding documentation, send a pull request.

---

## 1. Development Principles & Code Standards

All contributions must respect these engineering standards:

1. **Clean / Hexagonal Architecture**:
   - Keep business logic in `crates/bss-domain/` isolated from solver, database, CLI, and GUI dependencies (only `serde` is allowed).
   - Use `crates/bss-engine/src/application/ports/` to decouple use cases from specific algorithms, solvers, and databases.
   - New solvers or clusterers must be implemented as infrastructure adapters in `crates/bss-engine/src/infrastructure/`.
2. **Strict Compiler Governance**:
   - `unsafe_code = "forbid"` is non-negotiable for all workspace crates, and every `crates/*/Cargo.toml` member must inherit workspace lints via `[lints]` with `workspace = true`.
   - No dead code or unhandled warnings. The workspace lint tables in `Cargo.toml`, which are the source of truth:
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
   - All default-member crates must pass `cargo clippy -- -D warnings` and `cargo test`; on macOS, also run `cargo clippy --workspace --all-targets -- -D warnings` and `cargo test --workspace` to cover `bss-studio`.
3. **Mechanical Sympathy & Sparsity**:
   - Avoid dense matrix allocations in inner search loops.
   - Use sparse lookups (`ReachabilityMap`, `PriorityBuckets`) so the model only contains reachable pairs.
4. **Open-Source Solver Policy**:
   - We use the open-source **HiGHS** solver (via `good_lp`). Contributions must not introduce mandatory dependencies on proprietary commercial solvers (such as Gurobi or CPLEX).

---

## 2. Setting Up Your Development Environment

### Prerequisites
* **Rust**: 1.80 or later (`curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`)
* **Cargo**: Included with Rust
* **Git**: Version control

### Getting the Code
```bash
git clone https://github.com/maatiasalonso/bss-optimizer.git
cd bss-optimizer
cargo check
cargo test
```

---

## 3. Contribution Workflow

1. **Fork and Branch**:
   Create a descriptive branch for your work:
   ```bash
   git checkout -b feat/quantum-annealing-solver
   # or
   git checkout -b fix/geojson-coordinate-ordering
   ```

2. **Develop and Test**:
   Make sure all tests pass and your code is properly formatted:
   ```bash
   cargo fmt --check
   cargo clippy -- -D warnings
   cargo test
   ```

3. **Verify Locally**:
   Run an optimization and check that standard receipts and SQLite tracking behave as expected:
   ```bash
   cargo run --release -- run -k 15 --iterations 30
   cargo run --release -- analyze
   ```

4. **Commit Conventions**:
   Follow Conventional Commits:
   * `feat: add Genetic Algorithm spatial clusterer adapter`
   * `fix: correct bounding box calculation in GeoJSON exporter`
   * `docs: update ARCHITECTURE.md with sequence diagram`
   * `perf: optimize ReachabilityMap bitset lookup`

5. **Submit a Pull Request**:
   Push your branch to your fork and open a Pull Request with a clear description of:
   * What problem this solves.
   * How you tested it.
   * Measured runtime and objective if the change can affect them, taken from `paper-grid` (see section 5), with the machine named.

---

## 4. Areas for Contribution

We are actively seeking contributions in the following areas:
* **Interactive Web UI**: Lightweight visualizer using Leaflet or MapLibre to display district polygons and hub star-routes.
* **Additional Metaheuristics**: Adaptive Large Neighborhood Search (ALNS), Simulated Annealing, or Tabu Search adapters.
* **Vehicle Routing (VRP / TSP)**: not in scope today. The tool stops at districts and hubs; routing would be a new capability and needs an issue first.
* **Dynamic Time-of-Day Districting**: Modeling morning vs evening rush hour demand matrices.
* **New Benchmark Datasets**: Incorporating public Citi Bike (NYC), Divvy (Chicago), or BiciMAD (Madrid) station data.

---

## 5. Keeping the numbers true

Every number in the README comes from `benchmarks/paper-grid.json`, from `benchmarks/original-2020-baseline.json` (the runs of the original 2020 implementation, a record that is never re-measured) or from the paper's tables, with its source named. A paper number that could not be extracted reads "not extracted".

* **Owner**: the repository owner owns `benchmarks/paper-grid.json` and the gates (the CI checks and the branch protection on `master`). Contributors do not edit the stored files by hand.
* **The single refresh command** (runs the whole grid, writes the report and rewrites the README table between the `paper-grid:start` and `paper-grid:end` markers and the comparison between the `original-baseline:start` and `original-baseline:end` markers):
  ```bash
  cargo build --release
  ./target/release/bss-optimizer paper-grid --update-readme
  ```
  `paper-grid --from-file --update-readme` only re-renders the README from the stored file and runs no solver.
* **When to run it**: after a change to the solver adapter (`crates/bss-engine/src/infrastructure/solver/`), the optimize use case (`crates/bss-engine/src/application/use_cases/optimize.rs`), the loader (`crates/bss-engine/src/infrastructure/data_loader.rs`), an instance file in `data/`, the HiGHS version in `Cargo.lock`, or the crate version. The reasons are in [docs/adr/0001-benchmark-protocol.md](docs/adr/0001-benchmark-protocol.md).
* **Health signal after merge**: the required check **Build, Test & Lint** on `master` and on every pull request. GitHub e-mails the owner when a run fails.
* **When it is red**: `master` is fixed forward or reverted, in both cases by pull request. A gate is never disabled to get a change through.

## 6. Code of Conduct

We are committed to providing a welcoming, inclusive, and professional environment for everyone. Please be respectful, constructive, and collaborative in all discussions and pull requests.
