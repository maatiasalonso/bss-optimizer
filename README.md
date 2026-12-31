# Bicycle-Sharing System (BSS) Districting Optimizer

[![Rust](https://img.shields.io/badge/rust-1.80%2B-orange.svg?logo=rust)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Architecture: Hexagonal](https://img.shields.io/badge/Architecture-Hexagonal%20%2F%20DDD-green.svg)](ARCHITECTURE.md)
[![Solver: HiGHS](https://img.shields.io/badge/Solver-HiGHS%20(Open%20Source)-purple.svg)](https://highs.dev/)
[![Agents: AI Ready](https://img.shields.io/badge/Agents-AI%20Ready-blueviolet.svg)](AGENTS.md)

An operations research tool written in **Rust** that solves the **districting and hub-location** problem for bicycle-sharing systems: it chooses K hub stations and assigns every station to one hub so that the total station-to-hub distance is minimal, subject to a balance constraint (alpha) and a priority constraint (beta). It reads the instances of the paper below, including the 452-station instance from **Mexico City's ECOBICI**.

**Scope.** The tool does districting and hub location. It does not plan routes and it does not rebalance bikes: there is no vehicle routing, no truck scheduling and no bike-movement plan in the code. Terms are defined in [CONTEXT.md](CONTEXT.md).

---

## Measured results and the paper's published numbers

### What the paper publishes

Cabrera-Guerrero et al. (2022), *Mathematics* 10(22), 4175, is the baseline. Its results are plotted in figures (Figures 3 to 6); its tables are parameters and two ANOVAs. It prints no objective value, gap, zone diameter or computing time per experiment. What it does state:

| Item | Published value | Source |
|---|---|---|
| Instances | 452 stations with 15 zones; 224 stations with 7 zones; 228 stations with 7 zones | Section 4 |
| dmax | 2500 m | Table 2 |
| alpha (balance) | 0.2, 0.5 | Table 2 |
| beta (priority) | 5, 10 | Table 2 |
| Feasible experiments on that grid | 10 of 12 | Table 2 footer, Section 4.1 |
| Iterations N | 300, 600 | Table 3 |
| Step sets K | {1}, {2}, {3}, {1,2,3} | Table 3 |
| Neighbours per neighbourhood s | 3, 9 | Table 3 |
| Hardware | Intel Core i7-10700 at 2.9 GHz, 8 cores, 16 GB RAM, Ubuntu (printed as 20.02) | Section 4.1 |
| Software | rVNS in Julia v1.2; MIP through JuMP and Gurobi 7.5 | Section 4.1 |
| MIP time limit | 10,000 s | Section 4.1 |
| Computing time | most runs under 2500 s; 15 instances above 10,000 s are left out of Figure 6 | Section 4.2.2 |
| Optimality gap at which the MIP stops | 2.0 % | Section 4.1 |
| Stop after iterations without improvement | N/4 | Section 4.1 |
| Objective, gap and time per experiment | not extracted (figures only) | Figures 3 to 6 |

### What this repository measures

The table below is produced by `paper-grid` from [benchmarks/paper-grid.json](benchmarks/paper-grid.json). It is rendered by the command, never edited by hand:

```bash
cargo run --release -- paper-grid --from-file --update-readme
```

`--from-file` re-renders the stored report without running anything. Running `paper-grid` without it re-measures the whole grid and overwrites the stored file; the Runtime column shows how long that takes. See [CONTRIBUTING.md](CONTRIBUTING.md) for when to do that.

<!-- paper-grid:start -->
Measured 2026-12-09 on macos aarch64 (Apple M1 Pro, 8 cores) with HiGHS via good_lp and bss-optimizer 0.2.0. Seed 42, at most 300 iterations per cell, stopping after 75 consecutive iterations without improvement, neighbourhood size 3. An assignment model stops at a relative gap of 0.02 or after 10000 s. 14400 s wall-clock cap for the grid, checked before each cell starts, so a cell that starts before the cap runs to its end. Each setting is measured under two allocation rules. Free: a station may go to any hub within reach, and the search starts from the groups of Balanced / Constrained K-Means. Neighbour cells: the rule of the paper, where a station goes only to a hub in its own grid cell or in a cell beside it and a hub swap stays within those cells, on the grid named Grid cells of the paper. Hardware differs from the paper's, so no speedup ratio is claimed.

| Instance | Stations | K | alpha | beta | Allocation | Status | Feasible | Violations | Initial (m) | Best (m) | Iterations run | Runtime (ms) | Time-limited solves |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| data/PT_V1.dat | 224 | 7 | 0.2 | 5 | free | solved | yes | 0 | 177346 | 157983 | 199 | 168458 | 0 |
| data/PT_V1.dat | 224 | 7 | 0.2 | 5 | neighbour cells | solved | yes | 0 | 209985 | 159110 | 300 | 136921 | 0 |
| data/PT_V1.dat | 224 | 7 | 0.2 | 10 | free | solved | yes | 0 | 179534 | 155609 | 202 | 153936 | 0 |
| data/PT_V1.dat | 224 | 7 | 0.2 | 10 | neighbour cells | solved | yes | 0 | 204715 | 155865 | 300 | 195802 | 0 |
| data/PT_V1.dat | 224 | 7 | 0.5 | 5 | free | solved | yes | 0 | 157133 | 136621 | 295 | 44091 | 0 |
| data/PT_V1.dat | 224 | 7 | 0.5 | 5 | neighbour cells | solved | yes | 0 | 191022 | 138772 | 266 | 36316 | 0 |
| data/PT_V1.dat | 224 | 7 | 0.5 | 10 | free | solved | yes | 0 | 156687 | 132852 | 221 | 18485 | 0 |
| data/PT_V1.dat | 224 | 7 | 0.5 | 10 | neighbour cells | solved | yes | 0 | 179293 | 134884 | 188 | 32117 | 0 |
| data/PT_V2.dat | 228 | 7 | 0.2 | 5 | free | no feasible start | - | - | - | - | - | - | - |
| data/PT_V2.dat | 228 | 7 | 0.2 | 5 | neighbour cells | no feasible start | - | - | - | - | - | - | - |
| data/PT_V2.dat | 228 | 7 | 0.2 | 10 | free | no feasible start | - | - | - | - | - | - | - |
| data/PT_V2.dat | 228 | 7 | 0.2 | 10 | neighbour cells | no feasible start | - | - | - | - | - | - | - |
| data/PT_V2.dat | 228 | 7 | 0.5 | 5 | free | solved | yes | 0 | 187517 | 161580 | 300 | 180083 | 0 |
| data/PT_V2.dat | 228 | 7 | 0.5 | 5 | neighbour cells | solved | yes | 0 | 201810 | 162460 | 300 | 32299 | 0 |
| data/PT_V2.dat | 228 | 7 | 0.5 | 10 | free | solved | yes | 0 | 187517 | 160102 | 300 | 85082 | 0 |
| data/PT_V2.dat | 228 | 7 | 0.5 | 10 | neighbour cells | solved | yes | 0 | 201221 | 166492 | 300 | 26455 | 0 |
| data/Ins_PT_452_15.dat | 452 | 15 | 0.2 | 5 | free | solved | yes | 0 | 371807 | 322098 | 293 | 1189945 | 0 |
| data/Ins_PT_452_15.dat | 452 | 15 | 0.2 | 5 | neighbour cells | solved | yes | 0 | 382794 | 322212 | 300 | 1249796 | 0 |
| data/Ins_PT_452_15.dat | 452 | 15 | 0.2 | 10 | free | solved | yes | 0 | 373744 | 315007 | 300 | 1206114 | 0 |
| data/Ins_PT_452_15.dat | 452 | 15 | 0.2 | 10 | neighbour cells | solved | yes | 0 | 380175 | 324816 | 300 | 1136712 | 0 |
| data/Ins_PT_452_15.dat | 452 | 15 | 0.5 | 5 | free | solved | yes | 0 | 336932 | 275111 | 300 | 434191 | 0 |
| data/Ins_PT_452_15.dat | 452 | 15 | 0.5 | 5 | neighbour cells | solved | yes | 0 | 346145 | 279669 | 249 | 175619 | 0 |
| data/Ins_PT_452_15.dat | 452 | 15 | 0.5 | 10 | free | solved | yes | 0 | 336788 | 275954 | 300 | 290946 | 0 |
| data/Ins_PT_452_15.dat | 452 | 15 | 0.5 | 10 | neighbour cells | solved | yes | 0 | 344819 | 273393 | 300 | 305555 | 0 |
<!-- paper-grid:end -->

How to read it:

- Every row is checked by an independent constraint checker (`find_constraint_violations` in `crates/bss-domain/src/constraints.rs`). The checker, not the solver, decides the Feasible column. It verifies that each station is in exactly one zone, that there are K non-empty zones, that each hub is in its own zone, that each member is reachable from its hub, and the alpha and beta limits. On the neighbour-cell rows it also verifies that each member is in the grid cell of its hub or in a cell beside it.
- Beta is checked on priority tier 1 only, because all three instance files set `restrc_allprior` to 0. The stored results are not checked against beta on tiers 2 to 4. The paper states beta for every tier; see [ADR 0002](docs/adr/0002-deviations-from-the-paper.md).
- 20 of 24 rows are solved and feasible. `data/PT_V2.dat` at alpha 0.2 (beta 5 and beta 10) ends as no feasible start under both allocation rules: the initial search tried 2,000 hub sets and found none. This is not a proof of infeasibility. The result files of the original implementation hold no run of that instance at alpha 0.2 either.
- Each setting has two rows. Free: a station may go to any hub within reach; the search starts from balanced K-Means groups and swaps a hub inside its group. Neighbour cells: the grid-cell rule of the paper, where a station goes only to a hub in its own grid cell or in a cell beside it, and a hub swap stays within those cells. The paper shows its grid only as a figure; the grids and the neighbour tables used here are those of the original 2020 implementation, read from its code. See [ADR 0002](docs/adr/0002-deviations-from-the-paper.md).
- On the 10 settings solved under both rules, the neighbour-cell rows end at a higher objective than the free rows in 9, by 0.04 % to 4.0 %, and at a lower one in 1 (452 stations, alpha 0.5, beta 10: 273,393 m against 275,954 m). Their runtime is lower in 6 of the 10. This compares two modes of this code with one seed. The free rows are not the paper's algorithm without its grid, so the table does not test the paper's statement that the grid improves objective and running time.
- At most 300 iterations per cell, and a cell stops after 75 consecutive iterations without improvement; the paper ran 300 and 600 iterations with the same rule. One seed (42), no statistics over seeds. Each assignment model stops at a relative gap of 0.02 or after 10,000 s, as in the paper. The solver is HiGHS; the paper used Gurobi 7.5.
- No assignment model was stopped at the time limit in any row, per the Time-limited solves column. Under the gap the objective of a candidate is within 2 % of its optimum, not proven optimal. The Iterations run column shows where the rule of 75 iterations ended a cell before 300: 8 of the 20 solved rows.
- A looser beta does not always give a lower objective. Beta 10 ends above beta 5 under the free rule on the 452-station instance at alpha 0.5 (275,954 m against 275,111 m), and under the neighbour-cell rule on `data/PT_V2.dat` at alpha 0.5 (166,492 m against 162,460 m) and on the 452-station instance at alpha 0.2 (324,816 m against 322,212 m). The search is a heuristic and this is one seed.
- The Runtime column is the optimisation time of the cell. It leaves out instance loading, clustering and export. The wall-clock cap is checked before each cell starts, so a cell that starts before the cap runs to its end. The machine was not idle during the 2026-12-09 measurement (load averages of 31.8 before the start and 5.9 after the end on 8 cores; the run itself keeps 8 threads busy), so its runtimes are upper bounds, not clean timings. Objectives and feasibility do not depend on that load, because no solve was stopped at the time limit: the free rows end at the same objectives, after the same number of iterations, as in two earlier measurements taken under other loads.
- This is not a controlled comparison with the paper. Hardware, solver and language differ, the grid runs the lower of the two iteration counts of the paper, and the paper publishes no per-experiment objective or time. The runs of the original implementation give both; the next section sets them beside ours. No speedup or quality ratio is claimed. Deviations are listed in [docs/adr/0002-deviations-from-the-paper.md](docs/adr/0002-deviations-from-the-paper.md); the protocol is in [docs/adr/0001-benchmark-protocol.md](docs/adr/0001-benchmark-protocol.md).

### What the original implementation measured

The method was first implemented in 2020, in Julia with Gurobi. The result files of that implementation give what the paper does not print: an objective and a computing time for each run. They are stored in [benchmarks/original-2020-baseline.json](benchmarks/original-2020-baseline.json), and the table below sets them beside the rows above. It is rendered by `paper-grid --update-readme`, never edited by hand.

<!-- original-baseline:start -->
Original: one run per setting of the 2020 implementation (rVNS in Julia, assignment models solved by Gurobi with its default parameters), with 8 threads, at most 300 iterations, steps 1, 2, 3 and 3 neighbours per step. The stored file holds 195 runs of it. This repository: the rows of the table above. The machines, the solvers and the stop rule of an assignment model differ, so the numbers stand side by side and no ratio is derived from them.

| Instance | Stations | alpha | beta | Original best (m) | Original runtime (s) | Neighbour cells best (m) | Neighbour cells runtime (s) | Free best (m) | Free runtime (s) |
|---|---|---|---|---|---|---|---|---|---|
| data/PT_V1.dat | 224 | 0.2 | 5 | 161748 | 700 | 159110 | 137 | 157983 | 168 |
| data/PT_V1.dat | 224 | 0.2 | 10 | 160750 | 680 | 155865 | 196 | 155609 | 154 |
| data/PT_V1.dat | 224 | 0.5 | 5 | 140338 | 317 | 138772 | 36 | 136621 | 44 |
| data/PT_V1.dat | 224 | 0.5 | 10 | 138834 | 312 | 134884 | 32 | 132852 | 18 |
| data/PT_V2.dat | 228 | 0.2 | 5 | - | - | - | - | - | - |
| data/PT_V2.dat | 228 | 0.2 | 10 | - | - | - | - | - | - |
| data/PT_V2.dat | 228 | 0.5 | 5 | 165060 | 389 | 162460 | 32 | 161580 | 180 |
| data/PT_V2.dat | 228 | 0.5 | 10 | 166551 | 235 | 166492 | 26 | 160102 | 85 |
| data/Ins_PT_452_15.dat | 452 | 0.2 | 5 | 311514 | 8873 | 322212 | 1250 | 322098 | 1190 |
| data/Ins_PT_452_15.dat | 452 | 0.2 | 10 | 311809 | 32317 | 324816 | 1137 | 315007 | 1206 |
| data/Ins_PT_452_15.dat | 452 | 0.5 | 5 | 272794 | 3070 | 279669 | 176 | 275111 | 434 |
| data/Ins_PT_452_15.dat | 452 | 0.5 | 10 | 267415 | 2954 | 273393 | 306 | 275954 | 291 |
<!-- original-baseline:end -->

How to read it:

- A `-` means there is no number. The result files of the original hold no run of `data/PT_V2.dat` at alpha 0.2, and this repository finds no feasible start there.
- Objective: on the six settings of the two half instances, the neighbour-cell row ends at a lower objective than the original run. On the four settings of the 452-station instance, the original run ends lower.
- The table cannot tell the causes apart. The original solved each assignment model with the default parameters of Gurobi, and this repository stops HiGHS at a gap of 2 %. The model here forces a hub into its own zone, and the model of the original does not. A hub swap of the original draws the new hub from the cell of the old hub, and here also from the cells beside it. Each side is one run.
- Runtime: the original recorded the longer time in all 10 settings. Its result files name no machine and ours was under load, so this is not a statement about the speed of either code on equal hardware.

---

## Architecture and Governance

The codebase follows **Hexagonal Architecture (Ports and Adapters)** and **Domain-Driven Design (DDD)**:

* **Domain Layer (`crates/bss-domain/`)**: Domain invariants, strongly-typed primitives (`StationIndex`, `StationId`, `Meters`, `PriorityTier`, `NetFlow`), sparse spatial structures and the constraint checker. Depends only on `serde`; zero solver, database, CLI, or GUI dependencies.
* **Application Layer (`crates/bss-engine/src/application/`)**: Use cases and ports (`AssignmentSolverPort`, `SpatialClustererPort`, `CellLayoutPort`, `RunRepositoryPort`).
* **Infrastructure Layer (`crates/bss-engine/src/infrastructure/`)**: Adapters for the open-source **HiGHS** solver, Balanced K-Means, SQLite persistence (`districting.db`, behind the default-on `sqlite` feature) and the GeoJSON, receipt and benchmark-report exporters.
* **Presentation Layer (`crates/bss-cli/src/presentation/` and `crates/bss-studio/`)**: Typed CLI via `clap` and terminal tables via `comfy-table` in `bss-cli`; macOS GPUI desktop shell in `bss-studio`.
* **Governance**: the `[workspace.lints.*]` tables in `Cargo.toml`, reproduced in [AGENTS.md](AGENTS.md) and inherited by every workspace member via `[lints]` with `workspace = true`.

For details, see:
* **[ARCHITECTURE.md](ARCHITECTURE.md)**: MILP formulation, sparse reachability indexing, the search neighbourhood and component diagrams.
* **[CONTEXT.md](CONTEXT.md)**: glossary of alpha, beta, district, hub, priority tier, connectivity and dmax.
* **[AGENTS.md](AGENTS.md)**: invariants, commands and guidelines for AI coding agents.
* **[CONTRIBUTING.md](CONTRIBUTING.md)**: developer setup, workflow and how the stored numbers are kept true.

---

## Quick Start

```bash
cargo build --release
```
The binary is `target/release/bss-optimizer`.

### Desktop Studio (macOS)

The `bss-studio` workspace member targets GPUI on macOS and requires Xcode's Metal toolchain:

```bash
xcodebuild -downloadComponent MetalToolchain
cargo run -p bss-studio --release
```

---

## CLI Usage

### 1. Run Optimization (`run`)
```bash
./target/release/bss-optimizer run -k 15 --iterations 30 --method balanced
```

**Options (defaults are those of `run --help`):**
- `--dat-path <PATH>`: instance file (default: `data/Ins_PT_452_15.dat`).
- `-k, --clusters <K>`: number of districts and hubs (default: the instance's own K).
- `--method <balanced|kmeans|grid>`: spatial partitioning strategy (default: `balanced`).
- `-i, --iterations <N>`: search iterations (default: 30).
- `--neighborhood-size <S>`: candidate hub sets generated per step size (default: 3).
- `-b, --balance <ALPHA>`: balance ratio alpha (default: the instance value).
- `-p, --priority <BETA>`: priority tolerance beta (default: the instance value).
- `--allprior <true|false>`: apply beta to all four priority tiers or to Tier 1 only (default: the instance value).
- `-s, --seed <N>`: random seed (default: 42).
- `--solver-time-limit <SECONDS>`: optional HiGHS time limit per assignment model; unlimited by default.
- `--solver-mip-gap <GAP>`: optional relative gap at which HiGHS stops an assignment model; the paper used 0.02. Unset by default, so HiGHS runs to its own default gap.
- `--max-stale-iterations <N>`: stop after N consecutive iterations without improvement; the paper used a quarter of the iterations. Unset by default, so every iteration runs.
- `--neighbor-cells`: follow the grid-cell rule of the paper: a station goes only to a hub in its own grid cell or in a cell beside it, and a hub swap stays within those cells. It brings its own grid, so it cannot be combined with `--method`. Off by default.
- `--geojson-path <PATH>`: GeoJSON export path (default: `districts.geojson`).

A time limit bounds solver work per candidate without changing the constraints, so a result under a limit may not be optimal for that candidate:

```bash
./target/release/bss-optimizer run -k 15 --iterations 1 --solver-time-limit 1
```

A gap works the same way: a candidate's result is within that gap of its optimum, not proven optimal. One run under the stop rule of the paper, which is also what `paper-grid` uses:

```bash
./target/release/bss-optimizer run --iterations 300 --max-stale-iterations 75 --solver-mip-gap 0.02 --solver-time-limit 10000
```

A setting with no feasible initial hub set ends with a typed error naming alpha, beta, K and the attempts made, and a non-zero exit code.

### 2. Sweep over district counts (`sweep`)
```bash
./target/release/bss-optimizer sweep -k 8,10,12,14,15,16,18,20 --iterations 20
```

### 3. Historical analytics (`analyze`)
Summarise the hubs chosen across runs stored in `districting.db`:
```bash
./target/release/bss-optimizer analyze
```

### 4. List stored runs (`list`)
```bash
./target/release/bss-optimizer list
```

### 5. Compare clustering methods (`benchmark`)
Balanced K-Means, naive K-Means and the manual grid over several seeds:
```bash
./target/release/bss-optimizer benchmark --runs 3 --iterations 20
```

### 6. Measure the paper grid (`paper-grid`)
Re-measures every instance at every (alpha, beta) of the paper, once with free allocation and once under the neighbour-cell rule of the paper, checks each result and stores `benchmarks/paper-grid.json`. Flags: `--out`, `--quick`, `--solver-time-limit`, `--solver-mip-gap`, `--wall-clock-cap-seconds`, `--from-file`, `--update-readme`, `--readme`.

### 7. Tests
```bash
cargo test
```

---

## Run artifacts

Every `run` produces:

1. **Terminal table** with one row per district.
2. **SQLite database (`districting.db`)** with runs, iterations, district metrics and station-to-hub assignments.
3. **JSON receipt (`receipts/receipt_run_XXXX.json`)** with the run configuration, runtime in milliseconds and the improvements found.
4. **GeoJSON export (`districts.geojson`)**: open in [geojson.io](https://geojson.io) or Kepler.gl to see the districts and the lines from each hub to its stations.

---

## Academic Attribution and Citations

This software reimplements the model and uses the instances introduced in:

> **Cabrera-Guerrero, G., Álvarez, A., Vásquez, J., Maya Duque, P. A., & Villavicencio, L. (2022).**  
> *A VNS-Based Matheuristic to Solve the Districting Problem in Bicycle-Sharing Systems.*  
> **Mathematics**, 10(22), 4175. https://doi.org/10.3390/math10224175  
> *(Published under Creative Commons Attribution 4.0 International License - CC BY 4.0)*

### BibTeX
```bibtex
@article{cabrera2022vns,
  title={A VNS-Based Matheuristic to Solve the Districting Problem in Bicycle-Sharing Systems},
  author={Cabrera-Guerrero, Guillermo and {\'A}lvarez, An{\'\i}bal and V{\'a}squez, Joaqu{\'\i}n and Maya Duque, Pablo A. and Villavicencio, Lucas},
  journal={Mathematics},
  volume={10},
  number={22},
  pages={4175},
  year={2022},
  publisher={MDPI},
  doi={10.3390/math10224175}
}
```

### Related 2024 Work

> **Cabrera-Guerrero, G., Maya-Duque, P. A., Fernandez, I., Beltran, M., & Lagos, C. (2024).**
> *A Clustering Algorithm to Improve Local Search's Performance for a Public Bicycle Sharing System.*
> In *Optimization, Learning Algorithms and Applications*, pp. 19–32. Springer.
> https://doi.org/10.1007/978-3-031-77426-3_2

The chapter studies how k-means-generated spatial grids affect a local-search matheuristic. This project treats it as motivation for its k-means strategies. The predefined grid is retained as a 2022-style comparator, `kmeans` is the closest 2024-inspired strategy and `balanced` is an independent project adapter.

The full 2024 chapter is access-controlled. This repository therefore does not claim exact reproduction of its grid construction, dataset, parameters, numerical results or runtime.

---

## Data Acknowledgments

The station coordinates and trip telemetry are derived from **ECOBICI Mexico City**, published by the **Secretaría de Movilidad de la Ciudad de México (SEMOVI)** under the **CDMX Datos Abiertos** open data initiative.

---

## License

This project is licensed under the [MIT License](LICENSE) © 2026 Matias Alonso San Martin.
