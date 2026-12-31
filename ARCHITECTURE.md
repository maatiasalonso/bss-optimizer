# System Architecture and Technical Specification

`bss-optimizer` follows **Hexagonal Architecture (Ports and Adapters)** and **Domain-Driven Design (DDD)** to keep the model, the solver and the I/O independent and testable. It solves districting and hub location only; there is no routing and no rebalancing in the code. Terms are defined in [CONTEXT.md](CONTEXT.md).

---

## 1. High-Level Blueprint

```
┌────────────────────────────────────────────────────────────────────────┐
│                        PRESENTATION LAYER                              │
│         CLI Subcommands (`clap`)  │ Terminal Views (`comfy-table`)     │
└───────────────────────────────────┬────────────────────────────────────┘
                                    │
                                    ▼
┌────────────────────────────────────────────────────────────────────────┐
│                        APPLICATION LAYER                               │
│  Use Cases:                                                            │
│   • `OptimizeDistrictingUseCase` (parallel variable-neighbourhood      │
│     search over hub sets)                                              │
│   • `BenchmarkUseCase` (cross-algorithm comparative runner)            │
│   • paper-grid use case (measures the paper's grid)                    │
│                                                                        │
│  Port Interfaces:                                                      │
│   • `AssignmentSolverPort`                                             │
│   • `SpatialClustererPort`                                             │
│   • `RunRepositoryPort`                                                │
│   • `CellLayoutPort`                                                   │
└──────────────────┬─────────────────────────────────┬───────────────────┘
                   │                                 │
                   ▼                                 ▼
┌─────────────────────────────────────┐  ┌───────────────────────────────┐
│            DOMAIN LAYER             │  │     INFRASTRUCTURE LAYER      │
│  (`crates/bss-domain/`, serde only) │  │  (Concrete Technology)        │
│                                     │  │                               │
│  • Primitives: `StationIndex`,      │  │  • Solver: `HighsAdapter`     │
│    `StationId`, `Meters`, `NetFlow`,│  │    (sparse MIP via HiGHS)     │
│    `PriorityTier`, `CellIndex`      │  │  • Clustering: BalancedKMeans │
│  • Entities: `Station`, `District`  │  │    NaiveKMeans, ManualGrid    │
│  • Aggregates: `DistrictingSolution`│  │  • Persistence: SqliteRepo    │
│  • Spatial: `DistanceMatrix`,       │  │    (`districting.db`)         │
│    `ReachabilityMap`,               │  │  • Export: GeoJSON, receipt   │
│    `PriorityBuckets`,               │  │    JSON, paper-grid report    │
│    `CellNeighborhood`               │  │  • Grid cells: PaperCellGrid  │
│  • Checker: `find_constraint_       │  │  • Loader: instance files     │
│    violations`                       │  │    (`data_loader.rs`)         │
└─────────────────────────────────────┘  └───────────────────────────────┘
```

The repository is organized as a 4-crate virtual Cargo workspace:

* **`crates/bss-domain/`**: Domain layer; depends only on `serde` for serialization traits and has zero solver, database, CLI, or GUI dependencies.
* **`crates/bss-engine/`**: Application (`crates/bss-engine/src/application/`) and Infrastructure (`crates/bss-engine/src/infrastructure/`) layers; `application -> infrastructure` isolation is module-enforced, and `rusqlite` is gated behind the default-on `sqlite` feature.
* **`crates/bss-cli/`**: CLI presentation crate (`crates/bss-cli/src/presentation/`, package `bss-optimizer`).
* **`crates/bss-studio/`**: macOS GPUI desktop shell (excluded from `default-members` so Linux CI remains headless).

---

## 2. Domain Layer

`crates/bss-domain/` holds the invariants of the districting problem and knows nothing about solvers, SQL, CLIs, or GUIs (depending only on `serde`).

### Domain primitives (`types.rs`)
* **`StationIndex(usize)`**: internal 0-based index, used for arrays and distance-matrix lookups.
* **`StationId(usize)`**: real-world 1-based station ID, used in reports, receipts and GeoJSON.
* **`Meters(u32)`**: distance in metres, distinct from counts and ratios.
* **`NetFlow(i32)`**: net bike balance of a station, formatted with a sign.
* **`PriorityTier`**: Tier1 to Tier4, read from the instance file.

### Sparse spatial indexing (`spatial.rs`)
* **`ReachabilityMap`**: for each station, the stations it can be assigned to or from. A pair is reachable when its distance is at most dmax **and** the instance's `acc` flag for the pair is 1. The paper derives connectivity from dmax; honouring `acc` as well is an interpretation recorded in [ADR 0002](docs/adr/0002-deviations-from-the-paper.md). The map keeps the model sparse: only reachable pairs become decision variables.
* **`PriorityBuckets`**: station indices grouped by priority tier, so constraint construction reads one tier directly.

### Constraint checker (`constraints.rs`)
`find_constraint_violations` recomputes the following from the districts alone, without the solver: every station is in exactly one zone, there are K non-empty zones, each hub is in its own zone, each member is reachable from its hub, and alpha and beta hold in every zone. Under the neighbour-cell rule it also checks that each member is in the grid cell of its hub or in a cell beside it. Beta is checked on priority tier 1 only unless `allprior` is true; the three instance files set `restrc_allprior` to 0. The optimize use case applies it to its best solution and reports the violations; `paper-grid` applies it to every cell and stores its verdict. The checker, not the solver, decides feasibility.

---

## 3. Mathematical Formulation (Assignment Model)

Given stations $S$, a set of $K$ hubs $H \subset S$ and distances $d_{ij}$, the model assigns every station to one hub. $x_{ij} = 1$ means station $i$ belongs to hub $j$. Each candidate hub set is evaluated with this model, solved by HiGHS.

### Objective
$$\min \sum_{j \in H} \sum_{i \in S} d_{ij} \cdot x_{ij}$$

### Constraints
1. **Assignment**: $\sum_{j \in H} x_{ij} = 1 \quad \forall i \in S$.

2. **Connectivity**: $x_{ij}$ exists only for pairs with $d_{ij} \le d_{\max}$ and $\text{acc}_{ij} = 1$. Pairs outside the `ReachabilityMap` are never created as variables.

3. **Priority (beta)**: for each hub $j$ and each constrained tier $l$ (Tier 1 only, or all four tiers when `allprior` is true):
   $$\left| \sum_{i \in P_l} x_{ij} - \left\lfloor \frac{|P_l|}{K} \right\rfloor \right| \le \beta$$

4. **Balance (alpha)**: with $r^+_i$ the returns and $r^-_i$ the pickups of station $i$, for each hub $j$:
   $$\left| \sum_{i} (r^-_i - r^+_i)\, x_{ij} \right| \le \alpha \sum_{i} (r^-_i + r^+_i)\, x_{ij}$$

The model also forces each hub into its own zone ($x_{jj} = 1$). The checker applies the same limits to a finished assignment.

---

## 4. Search Pipeline

```
Step 1: Spatial partition of the stations into K groups (balanced K-Means, K-Means or grid)
               │
               ▼
Step 2: Initial hub set: one random station per group; accepted when the hubs cover every
        station and the assignment model is feasible. After a fixed bound of attempts
        (2,000 hub sets) the run stops with a typed error naming alpha, beta, K and the attempts.
               │
               ▼
Step 3: Iterations, each one a variable-neighbourhood step over step sizes 1, 2, 3
               │
               ▼
Step 4: Check the best solution with the independent checker
               │
               ▼
Step 5: Persist (SQLite, JSON receipt, GeoJSON)
```

### The neighbourhood
The code has one neighbourhood, parameterised by a step size $k \in \{1, 2, 3\}$ (`neighborhood_structure` in the optimize configuration):

* A candidate hub set is made by choosing $k$ groups of the initial partition at random and replacing each chosen group's hub with another station of the **same group**. Hub swaps are therefore restricted by the clustering.
* A candidate is rejected when it was already visited, repeats a hub, or leaves a station with no reachable hub. Generation makes a bounded number of attempts and may return fewer candidates than requested.
* Up to `neighborhood_size` candidates (CLI `--neighborhood-size`) are produced per step size. Each candidate is evaluated by solving the assignment model; evaluations run in parallel with Rayon. A candidate whose model is infeasible is dropped.
* Step sizes are tried in order 1, 2, 3. The first step size that finds a candidate better than the best so far ends the iteration; if none improves, the iteration ends without change.

Iterations stop when the requested count is reached or, with `--max-stale-iterations`, after that many consecutive iterations without improvement. The paper stops after N/4 iterations without improvement; `paper-grid` applies that rule and `run` applies it only when the flag is given. An assignment model can also stop at a relative gap between its best solution and its bound (`--solver-mip-gap`); the paper and `paper-grid` use 2 % ([ADR 0001](docs/adr/0001-benchmark-protocol.md)).

### The neighbour-cell rule of the paper
With `run --neighbor-cells`, and on the neighbour-cell rows of `paper-grid`, the search follows the grid-cell rule of the paper. A grid with K cells is laid over the stations (`PaperCellGrid`, behind `CellLayoutPort`), with a table of which cells are neighbours. The rule changes three things:

* The groups of the initial partition are the grid cells.
* A hub is swapped for a station of its own cell or of a neighbouring cell, so a hub can move to the cell beside it.
* A station may be assigned only to a hub in its own cell or in a neighbouring cell. The reachability map is narrowed to those pairs once (`ReachabilityMap::restricted_to_neighbor_cells`), so the assignment model has no variable for any other pair, and the checker reports a station outside them.

Which grid is used, and where it comes from, is in [ADR 0002](docs/adr/0002-deviations-from-the-paper.md).

### Parallelism
Candidates of one step size are evaluated concurrently with Rayon. The solver port must be `Send + Sync`.

### Solver limit
`--solver-time-limit <seconds>` applies a HiGHS limit to each assignment model. It keeps the formulation unchanged. When a model reaches the limit its objective is not proven optimal for that candidate; the stored grid in [README.md](README.md) states where this happens.

### Related 2024 clustering study
Cabrera-Guerrero et al. (2024), *A Clustering Algorithm to Improve Local Search's Performance for a Public Bicycle Sharing System*, Springer, pp. 19–32, DOI [10.1007/978-3-031-77426-3_2](https://doi.org/10.1007/978-3-031-77426-3_2), studies k-means-generated spatial grids to guide local search. Here, partitions guide the initial hub selection and restrict the hub swaps above; the predefined grid remains the 2022-style comparator. The full chapter is not openly accessible, so this is an independent adaptation, not a reproduction.

---

## 5. Measurement

`paper-grid` runs every instance at the paper's (alpha, beta) settings and stores one row per cell in `benchmarks/paper-grid.json`. The README table is rendered from that file. The protocol and the refresh rules are in [ADR 0001](docs/adr/0001-benchmark-protocol.md); differences from the paper are in [ADR 0002](docs/adr/0002-deviations-from-the-paper.md). This document makes no runtime claim: runtimes are recorded per machine in the stored file.

The gates that fail when the documents drift from the code or from the stored file are described in [ADR 0003](docs/adr/0003-docs-drift-gates.md). The workspace monorepo crate boundaries and GPUI desktop shell decisions are recorded in [ADR 0004](docs/adr/0004-workspace-monorepo-and-gpui-studio.md).

---

## 6. Persistence and Relational Schema (`districting.db`)

* **`runs`**: run metadata (run ID, timestamp, algorithm, seed, K, best objective, runtime ms).
* **`iterations`**: one record per iteration with its objective and whether it improved.
* **`clusters_summary`**: per-district metrics (hub station ID, station count, net flow, total flow, max radius, priority distribution).
* **`assignments`**: the station-to-hub mapping and its distance.

---

## 7. Receipts and GeoJSON

* **JSON receipt (`receipts/receipt_run_XXXX.json`)**: run configuration, runtime and improvements.
* **GeoJSON (`districts.geojson`)**: district convex hulls, station points with metadata (priority tier, capacity, flow) and lines from each hub to its stations, for [geojson.io](https://geojson.io) or GIS tools.

---

## 8. Known limits of the inputs

These are accepted today and no check rejects them.

* **Alpha above 1**: `--balance` takes any finite value of at least 0. At 1 or above the balance constraint can never bind, so such a run is reported as feasible for alpha whatever the flows are.
* **Unknown content in an instance file**: the loader reads the fields it knows. A key it does not know, or a row after the declared size of a matrix, is ignored and not reported.
* **Library callers**: `OptimizeDistrictingUseCase` panics when a clusterer returns an empty partition and when the neighbourhood structure is empty. The CLI passes neither, so no command reaches these panics; code that calls the use case directly must not pass them.
