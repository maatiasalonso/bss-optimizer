use bss_optimizer::application::ports::{AssignmentSolverPort, SpatialClustererPort};
use bss_optimizer::application::use_cases::{
    OptimizationConfig, OptimizationOutput, OptimizeDistrictingUseCase, OptimizeError,
};
use bss_optimizer::domain::{
    find_constraint_violations, ConstraintCheckInput, ConstraintKind, ConstraintViolation,
    DistrictingSolution, PriorityTier, StationIndex,
};
use bss_optimizer::infrastructure::clustering::BalancedKMeansClusterer;
use bss_optimizer::infrastructure::data_loader::{load_instance_from_files, ParsedInstance};
use bss_optimizer::infrastructure::solver::HighsAssignmentSolver;
use std::path::Path;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

const DEFAULT_BALANCE: f64 = 0.2;
const DEFAULT_PRIORITY: i32 = 5;
const SMALL_INSTANCE_PATH: &str = "data/PT_V1.dat";
const GEODATA_PATH: &str = "data/geodata.txt";
const SEED: u64 = 42;
const IMPOSSIBLE_BALANCE: f64 = -1.0;
const LOOSE_BALANCE: f64 = 0.5;
const PAPER_MIP_GAP: f64 = 0.02;
const STALE_SEARCH_ITERATION_CEILING: usize = 60;
const UNLIMITED_SEARCH_ITERATIONS: usize = 3;

fn workspace_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crate directory has parent")
        .parent()
        .expect("crates directory has workspace root parent")
}

fn load_small_instance() -> ParsedInstance {
    load_instance_from_files(
        workspace_root().join(SMALL_INSTANCE_PATH),
        workspace_root().join(GEODATA_PATH),
    )
    .expect("small instance must load")
}

fn build_solution(instance: &ParsedInstance, assignments: &[StationIndex]) -> DistrictingSolution {
    let mut hubs: Vec<StationIndex> = assignments.to_vec();
    hubs.sort_unstable();
    hubs.dedup();
    DistrictingSolution::build(&hubs, assignments, &instance.stations, &instance.distances)
}

fn check(
    solution: &DistrictingSolution,
    instance: &ParsedInstance,
    balance_ratio: f64,
    priority_tolerance: i32,
    all_priorities: bool,
) -> Vec<bss_optimizer::domain::ConstraintViolation> {
    find_constraint_violations(&ConstraintCheckInput {
        solution,
        stations: &instance.stations,
        reachability: &instance.reachability,
        balance_ratio,
        priority_tolerance,
        num_clusters: solution.hubs.len(),
        all_priorities,
        cell_neighborhood: None,
    })
}

fn everything_to_first_hub(instance: &ParsedInstance, hub_count: usize) -> DistrictingSolution {
    // Hubs are the first stations; every station is assigned to hub 0, the rest hold only themselves.
    let hub_zero = StationIndex(0);
    let assignments: Vec<StationIndex> = (0..instance.stations.len())
        .map(|station| {
            if station < hub_count {
                StationIndex(station)
            } else {
                hub_zero
            }
        })
        .collect();
    build_solution(instance, &assignments)
}

#[test]
fn solver_output_at_instance_defaults_has_no_violations() {
    let instance = load_small_instance();
    let solver = HighsAssignmentSolver::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        &instance.priority_buckets,
        instance.dmax,
    );
    let partitions =
        BalancedKMeansClusterer.partition(&instance.stations, instance.num_clusters, SEED);
    let config = OptimizationConfig {
        max_iterations: 1,
        max_stale_iterations: None,
        neighborhood_structure: vec![1],
        neighborhood_size: 1,
        balance: DEFAULT_BALANCE,
        priority: DEFAULT_PRIORITY,
        allprior: false,
        seed: SEED,
    };
    let output = OptimizeDistrictingUseCase::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        instance.dmax,
        &partitions,
        &solver as &dyn AssignmentSolverPort,
        config,
    )
    .execute(|_, _, _, _| {})
    .expect("small instance has a feasible start at 0.2 / 5");

    assert!(
        output.constraint_violations.is_empty(),
        "violations: {:?}",
        output.constraint_violations
    );
}

#[test]
fn alpha_violation_reports_district_and_measured_value() {
    let instance = load_small_instance();
    let solution = everything_to_first_hub(&instance, instance.num_clusters);
    let violations = check(&solution, &instance, 0.0, i32::MAX, false);

    let hub_zero_district = &solution.districts[0];
    let sum_plus: i32 = hub_zero_district
        .member_stations
        .iter()
        .map(|m| instance.stations[m.0].r_plus)
        .sum();
    let sum_minus: i32 = hub_zero_district
        .member_stations
        .iter()
        .map(|m| instance.stations[m.0].r_minus)
        .sum();
    let expected = f64::from((sum_plus - sum_minus).abs()) / f64::from(sum_plus + sum_minus);

    let found = violations
        .iter()
        .find(|v| v.district_index == 0 && v.constraint == ConstraintKind::Balance)
        .expect("district 0 must break alpha");
    assert!((found.measured_value - expected).abs() < 1e-9);
    assert!(expected > 0.0);
}

#[test]
// Reason: station counts are far below 2^52.
#[allow(clippy::cast_precision_loss)]
fn beta_violation_reports_district_and_measured_value() {
    let instance = load_small_instance();
    let solution = everything_to_first_hub(&instance, instance.num_clusters);
    let violations = check(&solution, &instance, 1.0, 0, false);

    let tier_one_total = instance
        .stations
        .iter()
        .filter(|s| s.priority == PriorityTier::Tier1)
        .count();
    let target = tier_one_total / instance.num_clusters;
    let district_count = solution.districts[0]
        .member_stations
        .iter()
        .filter(|m| instance.stations[m.0].priority == PriorityTier::Tier1)
        .count();
    let expected = district_count.abs_diff(target) as f64;

    let found = violations
        .iter()
        .find(|v| {
            v.district_index == 0
                && v.constraint
                    == ConstraintKind::Priority {
                        tier: PriorityTier::Tier1,
                    }
        })
        .expect("district 0 must break beta");
    assert!((found.measured_value - expected).abs() < f64::EPSILON);
    assert!(expected > 0.0);
}

#[test]
fn balance_of_one_passes_alpha_for_any_assignment() {
    let instance = load_small_instance();
    let solution = everything_to_first_hub(&instance, instance.num_clusters);
    let violations = check(&solution, &instance, 1.0, i32::MAX, false);
    assert!(
        violations
            .iter()
            .all(|v| v.constraint != ConstraintKind::Balance),
        "violations: {violations:?}"
    );
}

const HUB_ZONE_BALANCE: f64 = 0.2;
const HUB_ZONE_PRIORITY: i32 = 10;
const HUB_ZONE_ITERATIONS: usize = 3;
const HUB_ZONE_NEIGHBORHOOD_SIZE: usize = 3;

fn run_optimizer_with(
    instance: &ParsedInstance,
    solver: &dyn AssignmentSolverPort,
    balance: f64,
    priority: i32,
    iterations: usize,
) -> bss_optimizer::application::use_cases::OptimizationOutput {
    let partitions =
        BalancedKMeansClusterer.partition(&instance.stations, instance.num_clusters, SEED);
    OptimizeDistrictingUseCase::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        instance.dmax,
        &partitions,
        solver,
        OptimizationConfig {
            max_iterations: iterations,
            max_stale_iterations: None,
            neighborhood_structure: vec![1],
            neighborhood_size: HUB_ZONE_NEIGHBORHOOD_SIZE,
            balance,
            priority,
            allprior: false,
            seed: SEED,
        },
    )
    .execute(|_, _, _, _| {})
    .expect("PT_V1 has a feasible start at the tested setting")
}

#[test]
fn every_hub_is_a_member_of_its_own_zone_on_pt_v1_at_balance_0_2_priority_10() {
    let instance = load_small_instance();
    let solver = HighsAssignmentSolver::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        &instance.priority_buckets,
        instance.dmax,
    );
    let output = run_optimizer_with(
        &instance,
        &solver,
        HUB_ZONE_BALANCE,
        HUB_ZONE_PRIORITY,
        HUB_ZONE_ITERATIONS,
    );

    for district in &output.solution.districts {
        assert!(
            district.member_stations.contains(&district.hub_station),
            "hub {:?} is not in its own zone",
            district.hub_station
        );
    }
    assert!(
        output.constraint_violations.is_empty(),
        "violations: {:?}",
        output.constraint_violations
    );
}

#[test]
fn hub_moved_into_another_zone_is_a_violation() {
    let instance = load_small_instance();
    let mut solution = everything_to_first_hub(&instance, instance.num_clusters);
    let moved_hub = solution.districts[1].hub_station;
    solution.districts[1]
        .member_stations
        .retain(|&member| member != moved_hub);
    solution.districts[0].member_stations.push(moved_hub);
    let violations = find_constraint_violations(&lenient_input(&instance, &solution));
    assert!(violations.iter().any(|v| v.district_index == 1
        && v.constraint == ConstraintKind::HubNotInOwnZone { hub: moved_hub }));
}

/// Delegates to the real solver and counts every solve as time-limited, so the use case's difference over one run is observable without a real time limit.
#[derive(Debug)]
struct EveryCallTimeLimitedSolver<'a> {
    inner: HighsAssignmentSolver<'a>,
    calls: AtomicUsize,
}

impl AssignmentSolverPort for EveryCallTimeLimitedSolver<'_> {
    fn solve(
        &self,
        hubs: &[StationIndex],
        balance_ratio: f64,
        priority_tolerance: i32,
        all_priorities: bool,
    ) -> Option<DistrictingSolution> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        self.inner
            .solve(hubs, balance_ratio, priority_tolerance, all_priorities)
    }

    fn time_limited_solve_count(&self) -> usize {
        self.calls.load(Ordering::Relaxed)
    }
}

#[test]
fn run_reports_only_the_time_limited_solves_made_during_the_run() {
    let instance = load_small_instance();
    let solver = EveryCallTimeLimitedSolver {
        inner: HighsAssignmentSolver::new(
            &instance.stations,
            &instance.distances,
            &instance.reachability,
            &instance.priority_buckets,
            instance.dmax,
        ),
        calls: AtomicUsize::new(0),
    };
    let hubs_before_run: Vec<StationIndex> = (0..instance.num_clusters).map(StationIndex).collect();
    let _ = solver.solve(&hubs_before_run, 1.0, i32::MAX, false);
    let calls_before_run = solver.time_limited_solve_count();

    let output = run_optimizer_with(&instance, &solver, DEFAULT_BALANCE, DEFAULT_PRIORITY, 1);

    assert!(output.time_limited_solves > 0);
    assert_eq!(
        output.time_limited_solves,
        solver.time_limited_solve_count() - calls_before_run
    );
}

#[test]
fn solver_without_a_time_limit_reports_zero_time_limited_solves() {
    let instance = load_small_instance();
    let solver = HighsAssignmentSolver::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        &instance.priority_buckets,
        instance.dmax,
    );
    let output = run_optimizer_with(&instance, &solver, DEFAULT_BALANCE, DEFAULT_PRIORITY, 1);
    assert_eq!(output.time_limited_solves, 0);
    assert_eq!(NeverFeasibleSolver.time_limited_solve_count(), 0);
}

#[derive(Debug)]
struct NeverFeasibleSolver;

impl AssignmentSolverPort for NeverFeasibleSolver {
    fn solve(&self, _: &[StationIndex], _: f64, _: i32, _: bool) -> Option<DistrictingSolution> {
        None
    }
}

#[test]
fn impossible_setting_returns_error_naming_alpha_beta_and_k() {
    let instance = load_small_instance();
    let partitions =
        BalancedKMeansClusterer.partition(&instance.stations, instance.num_clusters, SEED);
    let config = OptimizationConfig {
        max_iterations: 1,
        max_stale_iterations: None,
        neighborhood_structure: vec![1],
        neighborhood_size: 1,
        balance: IMPOSSIBLE_BALANCE,
        priority: 0,
        allprior: false,
        seed: SEED,
    };
    let error = OptimizeDistrictingUseCase::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        instance.dmax,
        &partitions,
        &NeverFeasibleSolver,
        config,
    )
    .execute(|_, _, _, _| {})
    .expect_err("no solver result means no feasible start");

    assert!(matches!(
        error,
        OptimizeError::NoFeasibleInitialSolution { .. }
    ));
    let message = error.to_string();
    assert!(
        message.contains(&format!("alpha (balance) = {IMPOSSIBLE_BALANCE}")),
        "{message}"
    );
    assert!(message.contains("beta (priority) = 0"), "{message}");
    assert!(
        message.contains(&format!("K = {}", instance.num_clusters)),
        "{message}"
    );
}

#[test]
fn impossible_setting_exits_non_zero_without_panic() {
    let scratch = std::env::temp_dir().join("bss_constraint_feasibility_cli");
    std::fs::create_dir_all(&scratch).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_bss-optimizer"))
        .current_dir(workspace_root())
        .args([
            "run",
            "--dat-path",
            SMALL_INSTANCE_PATH,
            "--geo-path",
            GEODATA_PATH,
            "--db-path",
            scratch.join("unused.db").to_str().unwrap(),
            "--receipt-dir",
            scratch.join("receipts").to_str().unwrap(),
            "--geojson-path",
            scratch.join("districts.geojson").to_str().unwrap(),
            "--balance",
            "0",
            "--priority",
            "0",
            "--iterations",
            "1",
        ])
        .output()
        .expect("binary must start");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success());
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert!(
        stderr.contains("alpha") && stderr.contains("beta") && stderr.contains("K ="),
        "{stderr}"
    );
}

fn lenient_input<'a>(
    instance: &'a ParsedInstance,
    solution: &'a DistrictingSolution,
) -> ConstraintCheckInput<'a> {
    ConstraintCheckInput {
        solution,
        stations: &instance.stations,
        reachability: &instance.reachability,
        balance_ratio: 1.0,
        priority_tolerance: i32::MAX,
        num_clusters: solution.hubs.len(),
        all_priorities: false,
        cell_neighborhood: None,
    }
}

fn has_kind(violations: &[ConstraintViolation], kind: ConstraintKind) -> bool {
    violations.iter().any(|v| v.constraint == kind)
}

#[test]
fn station_in_two_districts_is_a_violation() {
    let instance = load_small_instance();
    let mut solution = everything_to_first_hub(&instance, instance.num_clusters);
    let doubled = StationIndex(100);
    solution.districts[1].member_stations.push(doubled);
    let violations = find_constraint_violations(&lenient_input(&instance, &solution));
    assert!(has_kind(
        &violations,
        ConstraintKind::StationInManyDistricts { station: doubled }
    ));
}

#[test]
fn station_in_no_district_is_a_violation() {
    let instance = load_small_instance();
    let mut solution = everything_to_first_hub(&instance, instance.num_clusters);
    let dropped = StationIndex(100);
    solution.districts[0]
        .member_stations
        .retain(|&member| member != dropped);
    let violations = find_constraint_violations(&lenient_input(&instance, &solution));
    assert!(has_kind(
        &violations,
        ConstraintKind::StationInNoDistrict { station: dropped }
    ));
}

#[test]
fn empty_district_is_a_violation() {
    let instance = load_small_instance();
    let mut solution = everything_to_first_hub(&instance, instance.num_clusters);
    solution.districts[1].member_stations.clear();
    let violations = find_constraint_violations(&lenient_input(&instance, &solution));
    assert!(violations
        .iter()
        .any(|v| v.district_index == 1 && v.constraint == ConstraintKind::EmptyDistrict));
}

#[test]
fn wrong_zone_count_is_a_violation() {
    let instance = load_small_instance();
    let solution = everything_to_first_hub(&instance, instance.num_clusters);
    let mut input = lenient_input(&instance, &solution);
    input.num_clusters = instance.num_clusters + 1;
    let violations = find_constraint_violations(&input);
    assert!(has_kind(&violations, ConstraintKind::DistrictCountMismatch));
}

#[test]
fn zero_clusters_is_a_violation_and_does_not_panic() {
    let instance = load_small_instance();
    let solution = everything_to_first_hub(&instance, instance.num_clusters);
    let mut input = lenient_input(&instance, &solution);
    input.num_clusters = 0;
    input.priority_tolerance = 0;
    let violations = find_constraint_violations(&input);
    assert!(has_kind(&violations, ConstraintKind::DistrictCountMismatch));
}

#[test]
fn member_not_reachable_from_its_hub_is_a_violation() {
    let instance = load_small_instance();
    let solution = everything_to_first_hub(&instance, instance.num_clusters);
    let hub_zero = StationIndex(0);
    let reachable = instance.reachability.reachable_from(hub_zero);
    let unreachable = (instance.num_clusters..instance.stations.len())
        .map(StationIndex)
        .find(|station| !reachable.contains(station))
        .expect("PT_V1 has stations beyond dmax of its first station");
    let violations = find_constraint_violations(&lenient_input(&instance, &solution));
    assert!(has_kind(
        &violations,
        ConstraintKind::MemberUnreachableFromHub {
            member: unreachable,
            hub: hub_zero,
        }
    ));
}

#[test]
fn member_index_outside_the_station_list_is_a_violation_not_a_panic() {
    let instance = load_small_instance();
    let mut solution = everything_to_first_hub(&instance, instance.num_clusters);
    let outside = StationIndex(instance.stations.len() + 5);
    solution.districts[0].member_stations.push(outside);
    let violations = find_constraint_violations(&lenient_input(&instance, &solution));
    assert!(has_kind(
        &violations,
        ConstraintKind::StationOutOfRange { station: outside }
    ));
}

#[test]
fn hub_index_outside_the_station_list_is_a_violation_not_a_panic() {
    let instance = load_small_instance();
    let mut solution = everything_to_first_hub(&instance, instance.num_clusters);
    let outside = StationIndex(instance.stations.len() + 5);
    solution.districts[0].hub_station = outside;
    let violations = find_constraint_violations(&lenient_input(&instance, &solution));
    assert!(has_kind(
        &violations,
        ConstraintKind::StationOutOfRange { station: outside }
    ));
}

#[test]
fn nan_alpha_counts_as_violated() {
    let instance = load_small_instance();
    let solution = everything_to_first_hub(&instance, instance.num_clusters);
    let violations = check(&solution, &instance, f64::NAN, i32::MAX, false);
    assert!(violations
        .iter()
        .any(|v| v.district_index == 0 && v.constraint == ConstraintKind::Balance));
}

fn build_solver(instance: &ParsedInstance) -> HighsAssignmentSolver<'_> {
    HighsAssignmentSolver::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        &instance.priority_buckets,
        instance.dmax,
    )
}

fn run_single_candidate_search(
    instance: &ParsedInstance,
    max_iterations: usize,
    max_stale_iterations: Option<usize>,
) -> OptimizationOutput {
    let solver = build_solver(instance);
    let partitions =
        BalancedKMeansClusterer.partition(&instance.stations, instance.num_clusters, SEED);
    OptimizeDistrictingUseCase::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        instance.dmax,
        &partitions,
        &solver as &dyn AssignmentSolverPort,
        OptimizationConfig {
            max_iterations,
            max_stale_iterations,
            neighborhood_structure: vec![1],
            neighborhood_size: 1,
            balance: LOOSE_BALANCE,
            priority: DEFAULT_PRIORITY,
            allprior: false,
            seed: SEED,
        },
    )
    .execute(|_, _, _, _| {})
    .expect("small instance has a feasible start at 0.5 / 5")
}

#[test]
fn search_with_a_stale_limit_of_one_ends_on_its_first_iteration_without_improvement() {
    let instance = load_small_instance();
    let output = run_single_candidate_search(&instance, STALE_SEARCH_ITERATION_CEILING, Some(1));

    let (last, earlier) = output
        .iterations
        .split_last()
        .expect("at least one iteration runs");
    assert!(
        !last.improved,
        "the run must end on an iteration without improvement"
    );
    assert!(
        earlier.iter().all(|log| log.improved),
        "an earlier iteration without improvement should have ended the run"
    );
    assert!(
        output.iterations.len() < STALE_SEARCH_ITERATION_CEILING,
        "ran all {} iterations",
        output.iterations.len()
    );
}

#[test]
fn search_without_a_stale_limit_runs_every_iteration() {
    let instance = load_small_instance();
    let output = run_single_candidate_search(&instance, UNLIMITED_SEARCH_ITERATIONS, None);

    assert_eq!(output.iterations.len(), UNLIMITED_SEARCH_ITERATIONS);
}

#[test]
fn solve_stopped_at_a_relative_gap_is_feasible_and_within_that_gap_of_the_full_solve() {
    let instance = load_small_instance();
    let hubs = run_single_candidate_search(&instance, 1, None)
        .solution
        .hubs;
    let full_solve = build_solver(&instance)
        .solve(&hubs, LOOSE_BALANCE, DEFAULT_PRIORITY, false)
        .expect("these hubs came from a feasible solution");
    let gap_solve = build_solver(&instance)
        .with_mip_gap(Some(PAPER_MIP_GAP))
        .solve(&hubs, LOOSE_BALANCE, DEFAULT_PRIORITY, false)
        .expect("a gap only stops the solve earlier, it cannot make it infeasible");

    // HiGHS measures the gap against the incumbent, so the incumbent is at most optimum / (1 - gap).
    let largest_allowed = f64::from(full_solve.total_distance.0) / (1.0 - PAPER_MIP_GAP);
    assert!(
        f64::from(gap_solve.total_distance.0) <= largest_allowed,
        "{} m is more than {PAPER_MIP_GAP} above {} m",
        gap_solve.total_distance.0,
        full_solve.total_distance.0
    );
    let violations = check(
        &gap_solve,
        &instance,
        LOOSE_BALANCE,
        DEFAULT_PRIORITY,
        false,
    );
    assert!(violations.is_empty(), "violations: {violations:?}");
}
