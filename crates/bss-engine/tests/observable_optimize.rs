use bss_domain::{find_constraint_violations, ConstraintCheckInput, Meters};
use bss_engine::application::ports::{AssignmentSolverPort, SpatialClustererPort};
use bss_engine::application::use_cases::{
    prepare_partition_and_reachability, OptimizationConfig, OptimizeDistrictingUseCase,
    OptimizeError,
};
use bss_engine::infrastructure::clustering::{BalancedKMeansClusterer, PaperCellGrid};
use bss_engine::infrastructure::data_loader::{load_instance_from_files, ParsedInstance};
use bss_engine::infrastructure::export::{
    match_baseline_settings, read_original_baseline, read_paper_grid_report, BaselineComparisonRow,
};
use bss_engine::infrastructure::solver::HighsAssignmentSolver;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

const SMALL_INSTANCE_PATH: &str = "data/PT_V1.dat";
const GEODATA_PATH: &str = "data/geodata.txt";
const PAPER_GRID_PATH: &str = "benchmarks/paper-grid.json";
const ORIGINAL_BASELINE_PATH: &str = "benchmarks/original-2020-baseline.json";
const SEED: u64 = 42;
const EXPECTED_GRID_SETTING_COUNT: usize = 12;
const EXPECTED_ORIGINAL_SOLVED_COUNT: usize = 10;

fn workspace_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/bss-engine has parent")
        .parent()
        .expect("crates directory has workspace root parent")
}

fn load_small_instance() -> ParsedInstance {
    let root = workspace_root();
    load_instance_from_files(root.join(SMALL_INSTANCE_PATH), root.join(GEODATA_PATH))
        .expect("PT_V1 instance must load")
}

fn test_config(instance: &ParsedInstance, max_iterations: usize) -> OptimizationConfig {
    OptimizationConfig {
        max_iterations,
        max_stale_iterations: None,
        neighborhood_structure: vec![1, 2],
        neighborhood_size: 2,
        balance: instance.default_balance,
        priority: instance.default_priority,
        allprior: instance.default_allprior,
        seed: SEED,
    }
}

#[derive(Debug)]
struct ObservedStep {
    iteration: usize,
    best_objective: Meters,
    improved: bool,
    num_improvements: usize,
    has_latest_iteration: bool,
}

#[test]
fn execute_observable_emits_initial_and_monotone_iterations() {
    let instance = load_small_instance();
    let prepared = prepare_partition_and_reachability(
        &instance.stations,
        &instance.reachability,
        instance.num_clusters,
        SEED,
        &BalancedKMeansClusterer,
        None,
    )
    .expect("clustering partition succeeds");
    let reachability = prepared.effective_reachability(&instance.reachability);
    let solver = HighsAssignmentSolver::new(
        &instance.stations,
        &instance.distances,
        reachability,
        &instance.priority_buckets,
        instance.dmax,
    );
    let config = test_config(&instance, 3);

    let mut observed = Vec::new();
    let output = OptimizeDistrictingUseCase::new(
        &instance.stations,
        &instance.distances,
        reachability,
        instance.dmax,
        &prepared.partitions,
        &solver as &dyn AssignmentSolverPort,
        config,
    )
    .execute_observable(None, |progress| {
        if let Some(latest) = progress.latest_iteration {
            assert_eq!(latest.iteration, progress.iteration);
            assert_eq!(latest.objective_value, progress.best_objective.0);
            assert_eq!(latest.improved, progress.improved);
        }
        assert_eq!(progress.best_solution.hubs.len(), instance.num_clusters);
        observed.push(ObservedStep {
            iteration: progress.iteration,
            best_objective: progress.best_objective,
            improved: progress.improved,
            num_improvements: progress.num_improvements,
            has_latest_iteration: progress.latest_iteration.is_some(),
        });
    })
    .expect("observable optimization succeeds");

    assert_eq!(observed.len(), 1 + output.iterations.len());
    assert_eq!(observed[0].iteration, 0);
    assert!(observed[0].improved);
    assert!(!observed[0].has_latest_iteration);
    assert_eq!(observed[0].best_objective, output.initial_objective);
    assert_eq!(observed[0].num_improvements, 0);

    for (idx, step) in observed.iter().enumerate().skip(1) {
        assert_eq!(step.iteration, idx);
        assert!(step.has_latest_iteration);
        assert!(
            step.best_objective <= observed[idx - 1].best_objective,
            "best objective must be monotone non-increasing"
        );
    }
    assert_eq!(
        observed
            .last()
            .expect("at least initial event")
            .best_objective,
        output.solution.total_distance
    );
    assert_eq!(output.constraint_violations, []);
}

#[test]
fn execute_and_execute_observable_match_bit_for_bit_on_same_seed() {
    let instance = load_small_instance();
    let partitions =
        BalancedKMeansClusterer.partition(&instance.stations, instance.num_clusters, SEED);
    let solver = HighsAssignmentSolver::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        &instance.priority_buckets,
        instance.dmax,
    );

    let legacy_output = OptimizeDistrictingUseCase::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        instance.dmax,
        &partitions,
        &solver as &dyn AssignmentSolverPort,
        test_config(&instance, 3),
    )
    .execute(|_, _, _, _| {})
    .expect("legacy execute succeeds");

    let observable_output = OptimizeDistrictingUseCase::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        instance.dmax,
        &partitions,
        &solver as &dyn AssignmentSolverPort,
        test_config(&instance, 3),
    )
    .execute_observable(None, |_| {})
    .expect("observable execute succeeds");

    assert_eq!(
        legacy_output.initial_objective,
        observable_output.initial_objective
    );
    assert_eq!(
        legacy_output.solution.total_distance,
        observable_output.solution.total_distance
    );
    assert_eq!(legacy_output.solution.hubs, observable_output.solution.hubs);
    assert_eq!(
        legacy_output.num_improvements,
        observable_output.num_improvements
    );
    assert_eq!(
        legacy_output.iterations.len(),
        observable_output.iterations.len()
    );
    for (left, right) in legacy_output
        .iterations
        .iter()
        .zip(&observable_output.iterations)
    {
        assert_eq!(left.iteration, right.iteration);
        assert_eq!(left.neighborhood_k, right.neighborhood_k);
        assert_eq!(left.objective_value, right.objective_value);
        assert_eq!(left.improved, right.improved);
    }
}

#[test]
fn pre_cancelled_flag_returns_cancelled_without_running_iterations() {
    let instance = load_small_instance();
    let partitions =
        BalancedKMeansClusterer.partition(&instance.stations, instance.num_clusters, SEED);
    let solver = HighsAssignmentSolver::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        &instance.priority_buckets,
        instance.dmax,
    );
    let cancel = AtomicBool::new(true);
    let mut events_seen = 0usize;

    let result = OptimizeDistrictingUseCase::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        instance.dmax,
        &partitions,
        &solver as &dyn AssignmentSolverPort,
        test_config(&instance, 3),
    )
    .execute_observable(Some(&cancel), |_| {
        events_seen += 1;
    });

    assert!(matches!(result, Err(OptimizeError::Cancelled)));
    assert_eq!(events_seen, 0);
}

#[test]
fn cancelling_inside_observer_on_iteration_one_returns_checked_incumbent() {
    let instance = load_small_instance();
    let partitions =
        BalancedKMeansClusterer.partition(&instance.stations, instance.num_clusters, SEED);
    let solver = HighsAssignmentSolver::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        &instance.priority_buckets,
        instance.dmax,
    );
    let cancel = AtomicBool::new(false);
    let mut emitted_iterations = Vec::new();

    let output = OptimizeDistrictingUseCase::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        instance.dmax,
        &partitions,
        &solver as &dyn AssignmentSolverPort,
        test_config(&instance, 5),
    )
    .execute_observable(Some(&cancel), |progress| {
        emitted_iterations.push(progress.iteration);
        if progress.iteration == 1 {
            cancel.store(true, Ordering::Relaxed);
        }
    })
    .expect("cancelling after iteration 0 returns best incumbent");

    assert_eq!(emitted_iterations, vec![0, 1]);
    assert_eq!(output.iterations.len(), 1);
    assert_eq!(output.constraint_violations, []);

    let rechecked = find_constraint_violations(&ConstraintCheckInput {
        solution: &output.solution,
        stations: &instance.stations,
        reachability: &instance.reachability,
        balance_ratio: instance.default_balance,
        priority_tolerance: instance.default_priority,
        num_clusters: instance.num_clusters,
        all_priorities: instance.default_allprior,
        cell_neighborhood: None,
    });
    assert_eq!(rechecked, []);
}

#[test]
fn match_baseline_settings_pairs_stored_grid_and_original_baseline() {
    let root = workspace_root();
    let report =
        read_paper_grid_report(&root.join(PAPER_GRID_PATH)).expect("paper-grid.json must parse");
    let baseline = read_original_baseline(&root.join(ORIGINAL_BASELINE_PATH))
        .expect("original-2020-baseline.json must parse");

    let rows: Vec<BaselineComparisonRow> = match_baseline_settings(&report, &baseline);
    assert_eq!(rows.len(), EXPECTED_GRID_SETTING_COUNT);

    let with_original = rows
        .iter()
        .filter(|row| row.original_best_m.is_some())
        .count();
    assert_eq!(with_original, EXPECTED_ORIGINAL_SOLVED_COUNT);

    let full_tight = rows
        .iter()
        .find(|row| {
            row.instance_file == "data/Ins_PT_452_15.dat"
                && (row.balance_alpha - 0.2).abs() < 1e-9
                && row.priority_beta == 5
        })
        .expect("452-station alpha=0.2 beta=5 setting must be present");
    assert_eq!(full_tight.stations, 452);
    assert_eq!(full_tight.original_best_m, Some(311_514));
    assert!(full_tight.original_runtime_s.is_some());
    assert!(full_tight.neighbour_cells_best_m.is_some());
    assert!(full_tight.free_best_m.is_some());
}

#[test]
fn prepare_partition_and_reachability_supports_free_and_neighbor_cells() {
    let instance = load_small_instance();

    let free = prepare_partition_and_reachability(
        &instance.stations,
        &instance.reachability,
        instance.num_clusters,
        SEED,
        &BalancedKMeansClusterer,
        None,
    )
    .expect("free partition succeeds");
    assert_eq!(
        free.partition_name,
        BalancedKMeansClusterer.algorithm_name()
    );
    assert_eq!(free.partitions.len(), instance.num_clusters);
    assert!(free.cell_neighborhood.is_none());
    assert!(free.restricted_reachability.is_none());
    assert_eq!(
        free.effective_reachability(&instance.reachability)
            .pair_count(),
        instance.reachability.pair_count()
    );

    let cells = prepare_partition_and_reachability(
        &instance.stations,
        &instance.reachability,
        instance.num_clusters,
        SEED,
        &BalancedKMeansClusterer,
        Some(&PaperCellGrid),
    )
    .expect("neighbor-cells partition succeeds");
    assert_eq!(cells.partitions.len(), instance.num_clusters);
    assert!(cells.cell_neighborhood.is_some());
    assert!(cells.restricted_reachability.is_some());
    assert!(
        cells
            .effective_reachability(&instance.reachability)
            .pair_count()
            <= instance.reachability.pair_count()
    );
}
