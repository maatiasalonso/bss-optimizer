# ADR 0001: Benchmark protocol for the paper grid

Status: accepted, 2026-12-06
Owner of the stored results: the repository owner

## Context

The project reimplements the districting method of Cabrera-Guerrero et al. (2022, *Mathematics* 10(22), 4175).
The README used to quote speed and quality figures that no run in the repository produced.
The paper publishes its settings and hardware but no absolute objective, gap or per-experiment time, so there is no
published number to put beside ours.
This ADR fixes what is measured, how, and what may be claimed from it.

## Decision

`bss-optimizer paper-grid` measures every instance at every paper setting, checks each result with the independent
constraint checker (`find_constraint_violations` in `src/domain/constraints.rs`) and stores one row per cell and allocation rule in
`benchmarks/paper-grid.json`. The checker decides feasibility, not the solver. It verifies that each station is in exactly one zone, that there are K non-empty
zones, that each hub is in its own zone, that each member is reachable from its hub, and the alpha and beta limits. Beta is
checked on priority tier 1 only under `restrc_allprior` 0, which all three instance files set (ADR 0002). On rows under the
neighbour-cell rule it also verifies that each member is in the grid cell of its hub or in a cell beside it.

### Like-for-like with the paper

Same as the paper:

- the three instance files in `data/` (452 stations with K 15, PT_V1 with 224 and K 7, PT_V2 with 228 and K 7), with K,
  dmax and priorities read from each file;
- the settings alpha (balance) in {0.2, 0.5} crossed with beta (priority) in {5, 10}: twelve cells;
- constraints alpha and beta applied to every district, `restrc_allprior` as in the file;
- a variable-neighbourhood search over hub sets with an exact assignment model per candidate;
- at most N = 300 iterations per cell, the lower of the paper's two values (300 and 600), and the paper's stop after N/4 = 75
  consecutive iterations without improvement;
- each assignment model stops at a relative gap of 2 % or after 10,000 s, whichever comes first, as in the paper;
- on the neighbour-cell rows, the grid-cell rule of the paper: a station goes only to a hub in its own grid cell or in a
  neighbouring one, and a hub swap stays within those cells (ADR 0002).

Different, and stated in the report:

- one configuration of the paper's factors: N 300, step sizes 1, 2, 3 and neighbourhood size 3; the paper also ran N 600,
  single step sizes and 9 neighbours;
- on the free rows, balanced K-Means as the initial partition and no cell rule; on the neighbour-cell rows, a grid that is
  the paper's only by assumption (ADR 0002);
- one seed (42), no statistics over seeds;
- HiGHS instead of Gurobi 7.5;
- connectivity is distance within dmax and `acc` = 1 (see ADR 0002), the paper derives it from dmax;
- on the free rows, hub swaps stay inside a cluster (see ADR 0002).

### Parameters

| Parameter | Value |
|---|---|
| Seed | 42 |
| Iterations per cell | at most 300 |
| Stop without improvement | 75 consecutive iterations (N/4) |
| Neighbourhood size | 3 |
| Allocation rules | free and neighbour cells; each of the twelve settings is measured under both, 24 rows |
| Solver stop per assignment model | relative gap 0.02 (`--solver-mip-gap`) or 10,000 s (`--solver-time-limit`), whichever comes first |
| Wall-clock cap for the grid | 14,400 s (`--wall-clock-cap-seconds`), checked before each cell; a running cell is never interrupted |
| Cell order | PT_V1, PT_V2, then the 452-station instance; per instance the four free cells run first, then the four neighbour-cell ones; the rows are stored as pairs |

### Rows

A cell is never left out. Each row records instance, stations, K, dmax, alpha, beta, the allocation rule (`cell_rule`: `free` or `neighbour_cells`), the clustering or grid it started from (`partition`), seed, iterations, neighbourhood
size, solver time limit, solver gap, stale-iteration limit, iterations run, status, feasibility from the checker, violation count, largest balance ratio, smallest and largest
Tier-1 count per district, initial and best objective in metres, improvements, runtime in ms and the count of assignment solves stopped at the solver limit
(time-limited solves). Runtime is the optimisation time of the cell and leaves out loading, clustering and export.
Status is `solved`, `no_feasible_start` (the initial search hit its bound of 2,000 hub sets and returned its typed error)
or `not_run_wall_clock_cap`. For the last two `no_solution_within_cap` is true and the numeric fields are null.
The machine is recorded once per file (the whole file is one run): OS, CPU architecture, CPU model, core count, solver,
crate version and date, plus the `schema` field `paper-grid/v1`.
The file also carries the quick-cell row (PT_V1, alpha 0.5, beta 10, 1 iteration).

### Hardware and speed

Runtimes are recorded per machine and are comparable only with runs on the same machine. The paper's hardware (Intel
i7-10700, 8 cores, 16 GB, Gurobi 7.5, Julia 1.2) differs from ours in CPU, solver and language, so **no speedup ratio is
claimed against the paper**, and none between files recorded on different hardware. The only time figures the paper gives
are its 10,000 s MIP limit and that most runs finished under 2,500 s; they are cited as such and not turned into a ratio.

### Tests

`tests/paper_grid.rs` runs the quick profile, checks its feasibility against the checker, bounds its runtime (60 s,
catching an order-of-magnitude regression only), compares its best objective for exact equality with the stored quick row
when OS and CPU architecture equal the recorded ones (otherwise it prints a note and skips), and fails when the stored crate
version differs from `Cargo.toml`. The full grid is never re-run inside a test. `tests/neighbour_cells.rs` covers the
neighbour-cell rule: which cells of the grid are neighbours, that a search under the rule leaves no station outside the
cells beside its hub (recomputed in the test from the cells alone), that the checker reports such a station, and that hub
swaps stay within those cells.

### Output safety

Paths are operator input. `--out` is refused when the file exists and has no `"schema": "paper-grid/v1"` field.
The README is refused unless it contains `<!-- paper-grid:start -->` followed by `<!-- paper-grid:end -->`; only the text
between them is replaced. No directory is created. Both refusals happen before any run starts.

### Re-measure of 2026-12-08 (earlier protocol)

This section describes a measurement under the earlier protocol: 20 iterations per cell and a 10 s limit per assignment model.
The stored file no longer holds these rows.

The grid was measured again on 2026-12-08, after the rule that forces each hub into its own zone (ADR 0002). Objectives of
some rows changed against the earlier file. The 452-station rows at alpha 0.2 have 98 and 119 time-limited solves, so they
depend on machine speed and load. The machine was under heavy unrelated load during this measurement (load averages of 42, 54 and 69 over the last 1, 5 and 15 minutes when the run ended, on 8 cores; read with uptime, the stored file has no field for it): the runtime column of this measurement is an upper bound, not a clean timing. Objectives and
feasibility do not depend on load, except in the rows with time-limited solves.

### Protocol change: the stop rule of the paper

The first stored grids ran 20 iterations per cell with a 10 s limit per assignment model and no gap, so HiGHS ran each model to
its own default gap. Both values were chosen to keep the grid inside a 20-minute cap; neither came from the paper. On the
452-station instance at alpha 0.2 that limit stopped many models before they finished.

One side-by-side run decided the change: 452 stations, alpha 0.2, beta 5, 20 iterations, seed 42, same machine, one run each.
These two runs are not in the stored file.

| Stop rule per assignment model | Runtime | Best objective | Models stopped at the time limit |
|---|---|---|---|
| 10 s limit, no gap | 400 s | 335,877 m | 91 |
| 2 % gap or 10,000 s, the rule of the paper | 42 s | 333,656 m | 0 |

The grid now follows the paper: each model stops at a 2 % gap or after 10,000 s, a cell runs at most 300 iterations and stops
after 75 consecutive iterations without improvement. The difference in objective between the two runs is one observation, not
evidence that a gap gives better results: under a gap a candidate is within 2 % of its optimum, not proven optimal.

### First measurement under this protocol (2026-12-09)

This section describes the first grid under this protocol, which held free rows only. The stored file no longer holds its
runtimes. It ran with `--wall-clock-cap-seconds 43200` and not the default of
14,400 s, because the machine was under heavy unrelated load; the line above the README table states the cap that was used.
The whole grid took 4,680 s. Load averages on 8 cores, read with uptime (the stored file has no field for them), were about
109 when the run started, about 138 at their highest and about 6.5 when it ended. The runtime column is an upper bound, not
a clean timing. No solve was stopped at the time limit, so objectives and feasibility do not depend on that load.

10 of 12 cells were solved and feasible. `data/PT_V2.dat` at alpha 0.2 had no feasible start, as under the earlier protocol.
Five cells ended on the rule of 75 iterations before reaching 300. Every solved cell ends at a lower objective than the same
cell under the earlier protocol, between 1.5 % and 5.9 % lower; the earlier rows ran 20 iterations, so this compares two
protocols, not two solvers.

### Measurement with both allocation rules (2026-12-09)

The stored file holds every setting under both allocation rules, measured with the default cap of 14,400 s. The whole grid
took 5,544 s. Load averages on 8 cores, read with uptime, were 5.9 before the start and 8.8 after the end; the run itself
keeps 8 threads busy. The runtime column is an upper bound, not a clean timing.

20 of 24 rows are solved and feasible, and no solve was stopped at the time limit. `data/PT_V2.dat` at alpha 0.2 has no
feasible start under either rule. The ten solved free rows end at the same objectives, after the same number of iterations,
as in the first measurement, which ran under a much heavier load.

Free against neighbour cells on the ten settings solved under both, from the stored rows:

| Instance | alpha | beta | Free (m) | Neighbour cells (m) | Difference | Free runtime (s) | Neighbour-cell runtime (s) |
|---|---|---|---|---|---|---|---|
| `data/PT_V1.dat` | 0.2 | 5 | 157,983 | 158,672 | +0.4 % | 131 | 161 |
| `data/PT_V1.dat` | 0.2 | 10 | 155,609 | 157,089 | +1.0 % | 114 | 152 |
| `data/PT_V1.dat` | 0.5 | 5 | 136,621 | 138,162 | +1.1 % | 41 | 19 |
| `data/PT_V1.dat` | 0.5 | 10 | 132,852 | 135,433 | +1.9 % | 19 | 39 |
| `data/PT_V2.dat` | 0.5 | 5 | 161,580 | 162,383 | +0.5 % | 63 | 9 |
| `data/PT_V2.dat` | 0.5 | 10 | 160,102 | 161,428 | +0.8 % | 65 | 16 |
| `data/Ins_PT_452_15.dat` | 0.2 | 5 | 322,098 | 326,335 | +1.3 % | 1032 | 891 |
| `data/Ins_PT_452_15.dat` | 0.2 | 10 | 315,007 | 325,439 | +3.3 % | 901 | 872 |
| `data/Ins_PT_452_15.dat` | 0.5 | 5 | 275,111 | 273,871 | -0.5 % | 330 | 222 |
| `data/Ins_PT_452_15.dat` | 0.5 | 10 | 275,954 | 277,797 | +0.7 % | 256 | 198 |

The neighbour-cell rule ends higher in nine settings and lower in one, and its runtime is lower in seven. This compares two
modes of this implementation with one seed. The free rows start from balanced K-Means groups and are not the paper's
algorithm without its grid, so the table does not test the paper's statement that the grid improves objective and running
time.

## Refresh

Command (single entry point, runs the grid, writes the report and rewrites the README table):

```bash
cargo build --release
./target/release/bss-optimizer paper-grid --update-readme
```

`--from-file` re-renders the README from the stored report without running anything.

The owner refreshes the stored results on any of these triggers:

- a change to the solver adapter (`src/infrastructure/solver/`);
- a change to the optimize use case (`src/application/use_cases/optimize.rs`);
- a change to the loader (`src/infrastructure/data_loader.rs`);
- a change to an instance file in `data/`;
- a HiGHS version change (a `good_lp` or `highs` bump in `Cargo.lock`);
- every crate version bump (a test fails until the file is re-recorded).

## Consequences

- The README can quote only numbers that are in the stored file, with the machine beside them.
- A cell without a feasible start is published as such; it is a finding about the search bound or the setting, not an error.
- Results from one machine are not reproducible to the millisecond on another; objectives are compared only on the
  recording platform.
