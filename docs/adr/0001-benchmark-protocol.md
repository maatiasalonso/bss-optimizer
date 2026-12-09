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
constraint checker (`find_constraint_violations` in `src/domain/constraints.rs`) and stores one row per cell in
`benchmarks/paper-grid.json`. The checker decides feasibility, not the solver. It verifies that each station is in exactly one zone, that there are K non-empty
zones, that each hub is in its own zone, that each member is reachable from its hub, and the alpha and beta limits. Beta is
checked on priority tier 1 only under `restrc_allprior` 0, which all three instance files set (ADR 0002).

### Like-for-like with the paper

Same as the paper:

- the three instance files in `data/` (452 stations with K 15, PT_V1 with 224 and K 7, PT_V2 with 228 and K 7), with K,
  dmax and priorities read from each file;
- the settings alpha (balance) in {0.2, 0.5} crossed with beta (priority) in {5, 10}: twelve cells;
- constraints alpha and beta applied to every district, `restrc_allprior` as in the file;
- a variable-neighbourhood search over hub sets with an exact assignment model per candidate.

Different, and stated in the report:

- iterations N = 20 (the paper used 300 and 600); this keeps the grid inside the wall-clock cap;
- neighbourhood size 3 and step sizes 1, 2, 3, the one neighbourhood the code has;
- balanced K-Means as the initial partition, one seed (42), no statistics over seeds;
- HiGHS with a 10 s limit per assignment model instead of Gurobi 7.5 with a 10,000 s limit;
- connectivity is distance within dmax and `acc` = 1 (see ADR 0002), the paper derives it from dmax;
- the paper's stop after N/4 iterations without improvement is not implemented.

### Parameters

| Parameter | Value |
|---|---|
| Seed | 42 |
| Iterations per cell | 20 |
| Neighbourhood size | 3 |
| Solver limit per assignment model | 10 s (`--solver-time-limit`) |
| Wall-clock cap for the grid | 1,200 s (`--wall-clock-cap-seconds`), checked before each cell; a running cell is never interrupted |
| Cell order | PT_V1, PT_V2, then the 452-station instance |

### Rows

A cell is never left out. Each row records instance, stations, K, dmax, alpha, beta, seed, iterations, neighbourhood
size, solver limit, status, feasibility from the checker, violation count, largest balance ratio, smallest and largest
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
version differs from `Cargo.toml`. The full grid is never re-run inside a test.

### Output safety

Paths are operator input. `--out` is refused when the file exists and has no `"schema": "paper-grid/v1"` field.
The README is refused unless it contains `<!-- paper-grid:start -->` followed by `<!-- paper-grid:end -->`; only the text
between them is replaced. No directory is created. Both refusals happen before any run starts.

### Re-measure of 2026-12-08

The grid was measured again on 2026-12-08, after the rule that forces each hub into its own zone (ADR 0002). Objectives of
some rows changed against the earlier file. The 452-station rows at alpha 0.2 have 98 and 119 time-limited solves, so they
depend on machine speed and load. The machine was under heavy unrelated load during this measurement (load averages of 42, 54 and 69 over the last 1, 5 and 15 minutes when the run ended, on 8 cores; read with uptime, the stored file has no field for it): the runtime column of this measurement is an upper bound, not a clean timing. Objectives and
feasibility do not depend on load, except in the rows with time-limited solves.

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
