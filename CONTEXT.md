# Glossary

Terms used in the code, the instance files and the documentation. The model is that of Cabrera-Guerrero et al. (2022), *Mathematics* 10(22), 4175; see [ADR 0002](docs/adr/0002-deviations-from-the-paper.md) for where this code differs from it.

| Term | Symbol or name in code | Meaning |
|---|---|---|
| Balance ratio | alpha, `balance`, `--balance` | Upper limit on how unbalanced a district's bike flow may be. For a district, the absolute difference between returns and pickups divided by their sum must not exceed alpha. Smaller alpha is stricter. |
| Priority tolerance | beta, `priority`, `--priority` | Upper limit on how far a district's count of stations of a priority tier may be from the even share of that tier, which is the tier's total divided by K, rounded down. Smaller beta is stricter. |
| District or zone | `District` | The set of stations assigned to one hub. Every station belongs to exactly one district. The number of districts is K. |
| Hub or centre | hub, `StationIndex` of the centre | The station chosen to represent a district. The objective sums the distances from each station to its hub. |
| Feasible | `is_feasible`, Feasible column | A result with no violation found by the independent checker `find_constraint_violations`: each station is in exactly one zone, there are K non-empty zones, each hub is in its own zone, each member is reachable from its hub, alpha holds in every zone, and beta holds on priority tier 1 (all four tiers only with `allprior`). Under the neighbour-cell rule each member must also be in the grid cell of its hub or in a cell beside it. The solver does not decide it. |
| Beta target | `compute_tier_targets` | The even share of a tier that beta is measured from: the tier's station total divided by K, rounded down (floor(total / K)). The paper's constraint uses total / K without rounding; see ADR 0002. |
| Priority tier | `PriorityTier` (Tier1 to Tier4) | A criticality class given to each station in the instance file. By default beta applies to Tier 1 only; with `allprior` it applies to all four tiers. |
| Connectivity | `acc` | A 0/1 flag per pair of stations in the instance file. In this code a pair is reachable when its distance is at most dmax and acc is 1. What acc encodes is open (Linear PER-111); see ADR 0002. |
| dmax | `dmax` | The maximum distance, in metres, between a station and the hub it is assigned to. |
| Net flow | `NetFlow` | A station's inflow minus outflow of bikes. |
| Step size | k in {1, 2, 3} | The number of hubs replaced at once when a neighbouring hub set is generated. |
| Neighbourhood size | s, `--neighborhood-size` | The number of candidate hub sets generated for each step size. |
| Stale-iteration limit | `--max-stale-iterations`, `stale_iteration_limit` | The number of consecutive iterations without improvement after which a search stops. The paper uses a quarter of its iterations; `paper-grid` uses 75. |
| Solver gap | `--solver-mip-gap`, `solver_mip_gap` | The relative distance between the best solution of an assignment model and its bound at which HiGHS stops that model. The paper and `paper-grid` use 0.02. |
| Benchmark cell | row in `benchmarks/paper-grid.json` | One instance at one (alpha, beta) setting under one allocation rule in the `paper-grid` report. |
| Grid cell | `CellIndex`, `CellNeighborhood` | A cell of the grid laid over the stations; the grid has K cells. Under the neighbour-cell rule the cells are the groups the search starts from. The three instances of the case study get the hand-made grids of the original 2020 implementation; any other set of stations gets rows of cells that hold about the same number of stations. See ADR 0002. |
| Neighbouring cells | `CellNeighborhood` | Two grid cells a station may be allocated across. On the hand-made grids they are the pairs of the table of the original implementation, which also pairs some cells that touch only at a corner. On balanced rows they are the cells that share a side or a part of one. |
| Original baseline | `OriginalBaseline`, `benchmarks/original-2020-baseline.json` | The stored runs of the original 2020 implementation (Julia, Gurobi): one objective and one computing time per run. The README sets the matching run beside each setting of the paper grid. |
| Allocation rule | `--neighbor-cells`, `cell_rule` | Which hubs a station may go to. Free: any hub within reach. Neighbour cells: the rule of the paper, only a hub in the station's own grid cell or in a neighbouring cell, with hub swaps limited to those cells too. |
