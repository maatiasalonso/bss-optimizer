use bss_optimizer::application::ports::{AssignmentSolverPort, CellLayoutPort};
use bss_optimizer::application::use_cases::{OptimizationConfig, OptimizeDistrictingUseCase};
use bss_optimizer::domain::{
    find_constraint_violations, CellIndex, CellNeighborhood, CellNeighborhoodError,
    ConstraintCheckInput, ConstraintKind, DistrictingSolution, Meters, StationIndex,
};
use bss_optimizer::infrastructure::clustering::PaperCellGrid;
use bss_optimizer::infrastructure::data_loader::{load_instance_from_files, ParsedInstance};
use bss_optimizer::infrastructure::solver::HighsAssignmentSolver;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;

const CASE_STUDY_INSTANCE_PATH: &str = "data/Ins_PT_452_15.dat";
const SMALL_INSTANCE_PATH: &str = "data/PT_V1.dat";
const GEODATA_PATH: &str = "data/geodata.txt";
const SEED: u64 = 42;
const LOOSE_BALANCE: f64 = 0.5;
const LOOSE_PRIORITY: i32 = 10;
const PAPER_MIP_GAP: f64 = 0.02;
const SWAP_SEARCH_ITERATIONS: usize = 30;
const FLAT_OBJECTIVE_M: u32 = 1;

/// Read off the hand-made grid: six cells in the north row, three below them, then three rows of two.
/// Cells that only touch at a corner (9 and 12, for one) are not neighbours.
const CASE_STUDY_NEIGHBOURS: [&[usize]; 15] = [
    &[1],
    &[0, 2, 6],
    &[1, 3, 6, 7],
    &[2, 4, 7, 8],
    &[3, 5, 8],
    &[4],
    &[1, 2, 7, 9],
    &[2, 3, 6, 8, 9, 10],
    &[3, 4, 7, 10],
    &[6, 7, 10, 11],
    &[7, 8, 9, 12],
    &[9, 12, 13],
    &[10, 11, 14],
    &[11, 14],
    &[12, 13],
];

fn load_instance(path: &str) -> ParsedInstance {
    load_instance_from_files(Path::new(path), Path::new(GEODATA_PATH)).expect("instance must load")
}

fn lay_cells(instance: &ParsedInstance) -> CellNeighborhood {
    PaperCellGrid
        .cell_neighborhood(&instance.stations, instance.num_clusters)
        .expect("the grid must cover the instance")
}

fn neighbour_positions(cells: &CellNeighborhood, cell_position: usize) -> Vec<usize> {
    cells
        .neighbor_cells_of(CellIndex(cell_position))
        .iter()
        .map(|cell| cell.0)
        .collect()
}

/// The rule recomputed from the cell of each station and the neighbour list alone.
fn is_in_or_beside(cells: &CellNeighborhood, station: StationIndex, hub: StationIndex) -> bool {
    let station_cell = cells.cell_of(station).expect("station has a cell").0;
    let hub_cell = cells.cell_of(hub).expect("hub has a cell").0;
    station_cell == hub_cell || neighbour_positions(cells, hub_cell).contains(&station_cell)
}

#[test]
fn case_study_grid_cells_are_neighbours_only_when_they_share_a_side() {
    let instance = load_instance(CASE_STUDY_INSTANCE_PATH);
    let cells = lay_cells(&instance);

    assert_eq!(cells.cells().len(), CASE_STUDY_NEIGHBOURS.len());
    for (cell_position, expected) in CASE_STUDY_NEIGHBOURS.iter().enumerate() {
        assert_eq!(
            neighbour_positions(&cells, cell_position),
            expected.to_vec(),
            "cell {cell_position}"
        );
    }
    assert!(!cells.are_same_or_neighbor_cells(CellIndex(9), CellIndex(12)));
    assert!(cells.are_same_or_neighbor_cells(CellIndex(9), CellIndex(9)));
}

#[test]
fn grid_for_another_cell_count_gives_cells_of_similar_size_in_rows() {
    let instance = load_instance(SMALL_INSTANCE_PATH);
    let cells = lay_cells(&instance);

    let sizes: Vec<usize> = cells.cells().iter().map(Vec::len).collect();
    assert_eq!(sizes.len(), instance.num_clusters);
    assert_eq!(sizes.iter().sum::<usize>(), instance.stations.len());
    let (smallest, largest) = (sizes.iter().min().unwrap(), sizes.iter().max().unwrap());
    assert!(largest - smallest <= 1, "cell sizes: {sizes:?}");

    // Seven cells make rows of three, two and two, from south to north.
    for (west, east) in [(0, 1), (1, 2), (3, 4), (5, 6)] {
        assert!(cells.are_same_or_neighbor_cells(CellIndex(west), CellIndex(east)));
    }
    for south in 0..3 {
        for north in 5..7 {
            assert!(
                !cells.are_same_or_neighbor_cells(CellIndex(south), CellIndex(north)),
                "cells {south} and {north} are two rows apart"
            );
        }
    }
    for left in 0..sizes.len() {
        for right in 0..sizes.len() {
            assert_eq!(
                cells.are_same_or_neighbor_cells(CellIndex(left), CellIndex(right)),
                cells.are_same_or_neighbor_cells(CellIndex(right), CellIndex(left))
            );
        }
    }
}

#[test]
fn cells_that_are_not_a_partition_are_refused() {
    let station = StationIndex;
    let pairs = [(CellIndex(0), CellIndex(1))];

    assert_eq!(
        CellNeighborhood::new(
            vec![vec![station(0)], vec![station(0), station(1)]],
            &pairs,
            2
        ),
        Err(CellNeighborhoodError::StationInManyCells {
            station: station(0)
        })
    );
    assert_eq!(
        CellNeighborhood::new(vec![vec![station(0)], vec![station(1)]], &pairs, 3),
        Err(CellNeighborhoodError::StationInNoCell {
            station: station(2)
        })
    );
    assert_eq!(
        CellNeighborhood::new(vec![vec![station(0)], vec![station(5)]], &pairs, 2),
        Err(CellNeighborhoodError::StationOutOfRange {
            station: station(5),
            num_stations: 2
        })
    );
    assert_eq!(
        CellNeighborhood::new(vec![vec![station(0), station(1)], Vec::new()], &pairs, 2),
        Err(CellNeighborhoodError::EmptyCell { cell: CellIndex(1) })
    );
    assert_eq!(
        CellNeighborhood::new(
            vec![vec![station(0)], vec![station(1)]],
            &[(CellIndex(0), CellIndex(2))],
            2
        ),
        Err(CellNeighborhoodError::NeighborCellOutOfRange {
            cell: CellIndex(2),
            cell_count: 2
        })
    );
}

#[test]
fn restricted_reachability_keeps_exactly_the_pairs_the_rule_allows() {
    let instance = load_instance(CASE_STUDY_INSTANCE_PATH);
    let cells = lay_cells(&instance);
    let restricted = instance.reachability.restricted_to_neighbor_cells(&cells);

    for centre_position in 0..instance.stations.len() {
        let centre = StationIndex(centre_position);
        let centre_cell = cells.cell_of(centre).unwrap().0;
        let expected: Vec<StationIndex> = instance
            .reachability
            .reachable_from(centre)
            .iter()
            .copied()
            .filter(|&station| {
                let station_cell = cells.cell_of(station).unwrap().0;
                station_cell == centre_cell
                    || CASE_STUDY_NEIGHBOURS[centre_cell].contains(&station_cell)
            })
            .collect();
        assert_eq!(restricted.reachable_from(centre), expected.as_slice());
    }
    assert!(restricted.pair_count() < instance.reachability.pair_count());
}

fn run_search_under_the_rule(instance: &ParsedInstance, iterations: usize) -> DistrictingSolution {
    let cells = lay_cells(instance);
    let restricted = instance.reachability.restricted_to_neighbor_cells(&cells);
    let solver = HighsAssignmentSolver::new(
        &instance.stations,
        &instance.distances,
        &restricted,
        &instance.priority_buckets,
        instance.dmax,
    )
    .with_mip_gap(Some(PAPER_MIP_GAP));
    let output = OptimizeDistrictingUseCase::new(
        &instance.stations,
        &instance.distances,
        &restricted,
        instance.dmax,
        cells.cells(),
        &solver as &dyn AssignmentSolverPort,
        OptimizationConfig {
            max_iterations: iterations,
            max_stale_iterations: None,
            neighborhood_structure: vec![1, 2, 3],
            neighborhood_size: 3,
            balance: LOOSE_BALANCE,
            priority: LOOSE_PRIORITY,
            allprior: false,
            seed: SEED,
        },
    )
    .with_cell_neighborhood(Some(&cells))
    .execute(|_, _, _, _| {})
    .expect("the instance has a feasible start under the rule at 0.5 / 10");

    assert!(
        output.constraint_violations.is_empty(),
        "violations: {:?}",
        output.constraint_violations
    );
    output.solution
}

#[test]
fn search_under_the_rule_keeps_every_station_in_or_beside_the_cell_of_its_hub() {
    for (instance_path, iterations) in [(SMALL_INSTANCE_PATH, 3), (CASE_STUDY_INSTANCE_PATH, 1)] {
        let instance = load_instance(instance_path);
        let cells = lay_cells(&instance);
        let solution = run_search_under_the_rule(&instance, iterations);

        for district in &solution.districts {
            for &member in &district.member_stations {
                assert!(
                    is_in_or_beside(&cells, member, district.hub_station),
                    "{instance_path}: station {member} is outside the cells beside hub {}",
                    district.hub_station
                );
            }
        }
    }
}

#[test]
fn checker_reports_a_station_outside_the_cells_beside_its_hub_only_under_the_rule() {
    let instance = load_instance(CASE_STUDY_INSTANCE_PATH);
    let cells = lay_cells(&instance);
    let hubs: Vec<StationIndex> = cells.cells().iter().map(|members| members[0]).collect();
    // Cells 0 and 5 are the two ends of the north row: far from being neighbours.
    let stray_station = cells.cells()[0][1];
    let far_hub = hubs[5];
    let assignments: Vec<StationIndex> = (0..instance.stations.len())
        .map(|station_position| {
            let station = StationIndex(station_position);
            if station == stray_station {
                far_hub
            } else {
                hubs[cells.cell_of(station).unwrap().0]
            }
        })
        .collect();
    let solution =
        DistrictingSolution::build(&hubs, &assignments, &instance.stations, &instance.distances);
    let check_with = |cell_neighborhood| {
        find_constraint_violations(&ConstraintCheckInput {
            solution: &solution,
            stations: &instance.stations,
            reachability: &instance.reachability,
            balance_ratio: 1.0,
            priority_tolerance: i32::MAX,
            num_clusters: hubs.len(),
            all_priorities: false,
            cell_neighborhood,
        })
    };
    let stray_kind = ConstraintKind::MemberOutsideNeighborCellsOfHub {
        member: stray_station,
        hub: far_hub,
    };

    let under_the_rule = check_with(Some(&cells));
    let cell_violations: Vec<_> = under_the_rule
        .iter()
        .filter(|violation| {
            matches!(
                violation.constraint,
                ConstraintKind::MemberOutsideNeighborCellsOfHub { .. }
            )
        })
        .collect();
    assert_eq!(cell_violations.len(), 1, "violations: {under_the_rule:?}");
    assert_eq!(cell_violations[0].constraint, stray_kind);
    assert!(cell_violations[0]
        .to_string()
        .contains("nor in a cell beside it"));

    assert!(check_with(None)
        .iter()
        .all(|violation| violation.constraint != stray_kind));
}

/// Accepts every hub set at the same objective, so the search never moves and each candidate is one swap round away
/// from the first hub set.
struct RecordingSolver<'a> {
    instance: &'a ParsedInstance,
    seen_hub_sets: Mutex<Vec<Vec<StationIndex>>>,
}

impl AssignmentSolverPort for RecordingSolver<'_> {
    fn solve(&self, hubs: &[StationIndex], _: f64, _: i32, _: bool) -> Option<DistrictingSolution> {
        self.seen_hub_sets.lock().unwrap().push(hubs.to_vec());
        let assignments = vec![hubs[0]; self.instance.stations.len()];
        let mut solution = DistrictingSolution::build(
            hubs,
            &assignments,
            &self.instance.stations,
            &self.instance.distances,
        );
        solution.total_distance = Meters(FLAT_OBJECTIVE_M);
        Some(solution)
    }
}

fn record_hub_sets(
    instance: &ParsedInstance,
    cells: &CellNeighborhood,
    is_rule_on: bool,
) -> Vec<Vec<StationIndex>> {
    let solver = RecordingSolver {
        instance,
        seen_hub_sets: Mutex::new(Vec::new()),
    };
    let _ = OptimizeDistrictingUseCase::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        instance.dmax,
        cells.cells(),
        &solver as &dyn AssignmentSolverPort,
        OptimizationConfig {
            max_iterations: SWAP_SEARCH_ITERATIONS,
            max_stale_iterations: None,
            neighborhood_structure: vec![1, 2, 3],
            neighborhood_size: 3,
            balance: 1.0,
            priority: i32::MAX,
            allprior: false,
            seed: SEED,
        },
    )
    .with_cell_neighborhood(is_rule_on.then_some(cells))
    .execute(|_, _, _, _| {})
    .expect("the recording solver accepts the first hub set");
    solver.seen_hub_sets.into_inner().unwrap()
}

#[test]
fn hub_swap_under_the_rule_stays_in_the_cell_of_the_hub_or_beside_it() {
    let instance = load_instance(CASE_STUDY_INSTANCE_PATH);
    let cells = lay_cells(&instance);

    let hub_sets = record_hub_sets(&instance, &cells, true);
    let (first_hub_set, candidates) = hub_sets.split_first().expect("a first hub set");
    assert!(
        candidates.len() >= SWAP_SEARCH_ITERATIONS,
        "the search must try other hub sets: {} seen",
        candidates.len()
    );
    let mut has_hub_that_left_its_cell = false;
    for candidate in candidates {
        for (slot, (&new_hub, &old_hub)) in candidate.iter().zip(first_hub_set).enumerate() {
            assert!(
                is_in_or_beside(&cells, new_hub, old_hub),
                "slot {slot}: hub {old_hub} was swapped for {new_hub}, outside the cells beside it"
            );
            has_hub_that_left_its_cell |= cells.cell_of(new_hub) != cells.cell_of(old_hub);
        }
    }
    assert!(
        has_hub_that_left_its_cell,
        "the rule lets a hub move to a cell beside its own"
    );
}

#[test]
fn hub_swap_without_the_rule_stays_in_its_group() {
    let instance = load_instance(CASE_STUDY_INSTANCE_PATH);
    let cells = lay_cells(&instance);

    let hub_sets = record_hub_sets(&instance, &cells, false);
    for hub_set in &hub_sets {
        for (slot, &hub) in hub_set.iter().enumerate() {
            assert_eq!(cells.cell_of(hub), Some(CellIndex(slot)));
        }
    }
}

#[test]
fn run_with_the_rule_prints_that_every_station_is_in_or_beside_the_cell_of_its_hub() {
    let directory = std::env::temp_dir().join("bss_neighbour_cells_run");
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("scratch directory must be creatable");

    let output = Command::new(env!("CARGO_BIN_EXE_bss-optimizer"))
        .args(["run", "--dat-path", SMALL_INSTANCE_PATH, "--neighbor-cells"])
        .args(["--iterations", "1", "--balance", "0.5", "--priority", "10"])
        .args(["--solver-mip-gap", "0.02"])
        .arg("--db-path")
        .arg(directory.join("runs.db"))
        .arg("--receipt-dir")
        .arg(directory.join("receipts"))
        .arg("--geojson-path")
        .arg(directory.join("districts.geojson"))
        .output()
        .expect("binary must start");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(output.status.success(), "stdout: {stdout}");
    assert!(stdout.contains("Grid cells of the paper"));
    assert!(stdout.contains("reachable pairs stay allowed"));
    assert!(stdout.contains(
        "Grid-cell rule: every station is in the grid cell of its hub or in a cell beside it"
    ));
}
