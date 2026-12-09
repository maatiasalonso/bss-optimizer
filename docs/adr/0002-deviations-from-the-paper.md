# ADR 0002: Deviations from the paper

Status: accepted, 2026-12-06

## Context

This code reimplements the districting method of Cabrera-Guerrero et al. (2022, *Mathematics* 10(22), 4175).
It is not a line-by-line port. This ADR lists what the paper describes and the code does not do, and what the code does
differently, each with its reason. The benchmark protocol is ADR 0001.

## Not implemented

### Allocation limited to neighbouring grid cells
The paper lets a station be assigned only to a hub in its own grid cell or in a neighbouring cell. The code
has no such allocation step. Reason: not built; the clustering adapters restrict the hub swaps instead (see below), which is a different restriction. A paper mode with neighbour cells is tracked in Linear PER-120.

### Stop after N/4 iterations without improvement
The paper stops the search when the iteration counter reaches N or after N/4 consecutive iterations without improvement.
The code stops only at N. Reason: not built; with a fixed iteration count every row of the stored grid runs the same number of iterations.
Tracked in Linear PER-120.

## Differs

### Clustering seeds the hub set and restricts the hub swaps
The initial hub set takes one station from each group of a spatial partition (balanced K-Means by default, K-Means or a
manual grid by option), and each swap replaces a hub with another station of the same group. The paper's neighbourhood
moves are not limited to one group. Reason: the 2024 follow-up studies k-means grids as a guide for local search, and the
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

### Solver and limits
HiGHS with a 10 s limit per assignment model replaces Gurobi 7.5 with a 10,000 s limit; iterations are 20 where the paper used
300 and 600; one seed (42). Hardware differs. These make the stored grid not comparable with the paper's runtimes, and no
speedup or quality ratio is claimed. Where a model hits the limit its objective is not proven optimal for that candidate.

### No feasible start
The initial search tries 2,000 hub sets and returns a typed error naming alpha, beta, K and the attempts. In the stored grid
this ends `data/PT_V2.dat` at alpha 0.2 with beta 5 and with beta 10. It is not a proof that those cells are infeasible;
the paper reports 10 of its 12 cells as feasible. Follow-up: Linear PER-121.

## Consequences

- Stored results describe this implementation, not the paper's algorithm.
- Closing the first two items is a feature (Linear PER-120), not a documentation fix.
