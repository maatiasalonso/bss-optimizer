# ADR 0002: Deviations from the paper

Status: accepted, 2026-12-06

## Context

This code reimplements the districting method of Cabrera-Guerrero et al. (2022, *Mathematics* 10(22), 4175).
It is not a line-by-line port. This ADR lists what the paper describes and the code does not do, and what the code does
differently, each with its reason. The benchmark protocol is ADR 0001.

## Follows the paper

### Stop rule of the search
The search stops when the iteration counter reaches N or after a set number of consecutive iterations without improvement
(`--max-stale-iterations`). The paper uses N/4. `paper-grid` applies it: at most 300 iterations, 75 without improvement.
`run` applies it only when the flag is given. The first version of this code stopped only at N.

### Stop rule of each assignment model
An assignment model stops at a relative gap between its best solution and its bound (`--solver-mip-gap`) or at a time limit
(`--solver-time-limit`), whichever comes first. The paper uses a gap of 2 % and 10,000 s, and `paper-grid` uses the same values.
`run` sets neither unless the flags are given, so HiGHS then runs to its own default gap. The first version of the stored grid
used a 10 s limit and no gap; ADR 0001 records why that changed.

### Grid cells and neighbouring cells
The paper lays a grid with K cells over the map and calls two cells neighbours when they share a side or a part of one. A
station may go only to a hub in its own cell or in a neighbouring cell, and a hub may be swapped only for a station of those
cells. `run --neighbor-cells` and the neighbour-cell rows of `paper-grid` do the same: the search starts with one hub per
cell, a hub is swapped for a station of its cell or of a cell beside it, the assignment model has variables only for pairs in
the same or in neighbouring cells, and the checker reports any station outside them. It is an option. Without it the search
runs as described under Differs.

The paper shows its grid as a figure (Figure 2b) and prints no coordinates. The grids here are those of the original 2020
implementation of the method, read from its code:

- Each instance of the case study has a hand-made grid: 15 cells for the 452-station instance (six cells in the north row,
  three below them, then three rows of two), 7 for PT_V1 and 7 for PT_V2. The box edges, and the test that puts a station in
  a box, are the original's. `PaperCellGrid` picks the grid with the asked number of cells that holds every station.
- Which cells are neighbours is the table of the original, written out in `src/infrastructure/clustering/paper_cells.rs`. It
  is not derived from the boxes: in the rows of two cells the original also pairs the cells that touch only at a corner,
  which is wider than the wording of the paper (a shared side or a part of one).
- Any other set of stations has no published grid. The code cuts the stations into rows from south to north and each row
  into cells from west to east, so that every cell holds about the same number of stations.

One point follows the paper and not the original code: under the rule a hub may be swapped for a station of its own cell or
of a neighbouring cell, as the paper states. The original draws the new hub from the cell of the old hub only.

An earlier version of this code used balanced rows for PT_V1 and PT_V2 and derived the neighbours of the 15-cell grid from
shared sides, because the original code had not been read yet. ADR 0001 describes the measurement taken with it.

## Differs

### Clustering seeds the hub set and restricts the hub swaps
The initial hub set takes one station from each group of a spatial partition (balanced K-Means by default, K-Means or a
manual grid by option), and each swap replaces a hub with another station of the same group. The paper's neighbourhood
moves are not limited to one group. This is the default; under `--neighbor-cells` the groups are the grid cells and a swap
may also take a station of a neighbouring cell, as in the paper. Reason: the 2024 follow-up studies k-means grids as a guide for local search, and the
restriction keeps candidate generation cheap and every candidate coverable. It narrows the search space, so the code can miss
hub sets the paper's neighbourhood could reach.

### One neighbourhood with step sizes 1 to 3
The code has one neighbourhood, parameterised by step sizes 1, 2 and 3, tried in that order. The paper compares the step sets
{1}, {2}, {3} and {1,2,3} (Table 3). Reason: the code was built with this one neighbourhood, and the paper's comparison of step sets is not reproduced
(its pilot, Table 1, found step size 1 gave most of the improvements). The paper's two neighbour counts (3 and 9) are reduced to the code's
configurable `--neighborhood-size`, 3 in the stored grid.

### Connectivity interpretation
A pair of stations is reachable when its distance is at most dmax **and** the instance file's `acc` flag for the pair is 1.
The paper derives connectivity from dmax. The instance files carry `acc` as well, and it is 0 for 480 pairs of the 452-station
instance, 326 of them within 2,500 m, so ignoring it would assign stations to hubs the file marks as not connected. Applying
both honours the file. What `acc` encodes is not established: Linear PER-111 is the spike to confirm it. Until then this is an
interpretation, and results depend on it.

### Beta target is rounded down
The code takes the target for beta as floor(total / K) of a tier, where the paper's constraint uses total / K. With whole station counts the two differ only at the lower bound of the limit. In every stored row that lower bound is below zero, so the change alters no stored result.

### A hub is forced into its own zone
The assignment model and the checker require each hub to be a member of its own zone. The paper's printed model does not require it, and neither does the model of the original code. Reason: a hub that sits in another zone has no district of its own to represent. Results were measured again after this rule (ADR 0001).

### Beta covers tier 1 only
All three instance files set `restrc_allprior` to 0, so beta is applied to priority tier 1 only and the stored results are not checked against beta on tiers 2 to 4. The paper states beta for every tier. The code can apply it to all four tiers (`--allprior true`); no stored row does.

### Solver and limits
HiGHS replaces Gurobi 7.5. The stop rules of the search and of each assignment model are those of the paper (see Follows the
paper). The stored grid runs at most 300 iterations per cell, the lower of the two counts of the paper (300 and 600), with one
seed (42). Hardware differs, and the paper prints no per-experiment objective or runtime, so no speedup or quality ratio is
claimed. The code of the original implementation sets neither a gap nor a time limit for Gurobi, so its stored runs
(`benchmarks/original-2020-baseline.json`) solved every assignment model with the default parameters of that solver. Under the gap the objective of a candidate is within 2 % of its optimum, not proven optimal. The stored file counts
per row the solves stopped at the time limit: none in the measurement of 2026-12-09.

### No feasible start
The initial search tries 2,000 hub sets and returns a typed error naming alpha, beta, K and the attempts. In the stored grid
this ends `data/PT_V2.dat` at alpha 0.2 with beta 5 and with beta 10. It is not a proof that those cells are infeasible;
the paper reports 10 of its 12 cells as feasible. Follow-up: Linear PER-121.

## Open point

### Objective: largest distance or sum of distances
The paper prints its objective as the largest pairwise distance inside a zone, but describes it in prose as the sum of the distances to the centre. The code uses the sum of the distances from each station to its hub. Which one the paper means is not settled here. If it is the largest distance, the stored objectives are not comparable with it.

## Consequences

- Stored results describe this implementation, not the paper's algorithm.
- The stored grid holds every setting under both allocation rules, so the effect of the neighbour-cell rule on this
  implementation can be read from one file. It says nothing about the paper's own results.
- The runs of the original implementation are stored in `benchmarks/original-2020-baseline.json` and set beside the grid
  in the README. They are the only objectives and computing times per run of the method at hand, since the paper prints
  none. The machines, the solvers and the deviations above differ between the two, so no ratio is derived.
