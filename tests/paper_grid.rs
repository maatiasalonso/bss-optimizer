use bss_optimizer::application::ports::{AssignmentSolverPort, SpatialClustererPort};
use bss_optimizer::application::use_cases::{
    OptimizationConfig, OptimizeDistrictingUseCase, PaperGridConfig, PaperGridEnvironmentPort,
    PaperGridError, PaperGridInstanceView, PaperGridSolverLimits, PaperGridStatus,
    PaperGridUseCase,
};
use bss_optimizer::domain::{
    find_constraint_violations, ConstraintCheckInput, DistrictingSolution, StationIndex,
};
use bss_optimizer::infrastructure::clustering::BalancedKMeansClusterer;
use bss_optimizer::infrastructure::data_loader::load_instance_from_files;
use bss_optimizer::infrastructure::export::{
    read_paper_grid_report, render_markdown_table, replace_between_markers,
    HighsPaperGridEnvironment, MachineDescription, PaperGridReport,
};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

const COMMITTED_REPORT_PATH: &str = "benchmarks/paper-grid.json";
const GEODATA_PATH: &str = "data/geodata.txt";
const QUICK_RUNTIME_BOUND_SECONDS: u64 = 60;
const SHORT_SOLVER_LIMITS: PaperGridSolverLimits = PaperGridSolverLimits {
    time_limit_seconds: 1.0,
    mip_gap: 0.02,
};
const EXPECTED_GRID_ROW_COUNT: usize = 12;
const EXPECTED_INSTANCES: [&str; 3] =
    ["data/PT_V1.dat", "data/PT_V2.dat", "data/Ins_PT_452_15.dat"];
const README_WITH_MARKERS: &str =
    "# Title\n\n<!-- paper-grid:start -->\nstale\n<!-- paper-grid:end -->\n\nfooter\n";

fn scratch_directory(test_name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("bss_paper_grid_{test_name}"));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("scratch directory must be creatable");
    directory
}

fn run_paper_grid(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_bss-optimizer"))
        .arg("paper-grid")
        .args(arguments)
        .output()
        .expect("binary must start")
}

fn path_text(path: &Path) -> &str {
    path.to_str().expect("scratch path must be UTF-8")
}

fn run_quick_profile() -> PaperGridReport {
    let environment = HighsPaperGridEnvironment::new(PathBuf::from(GEODATA_PATH));
    let results = PaperGridUseCase::new(
        &environment,
        &BalancedKMeansClusterer,
        PaperGridConfig::quick_profile(PaperGridSolverLimits::PAPER),
    )
    .execute()
    .expect("quick profile must run");
    PaperGridReport::from_results(results, 0)
}

fn load_committed_report() -> PaperGridReport {
    read_paper_grid_report(Path::new(COMMITTED_REPORT_PATH)).expect("committed report must parse")
}

#[test]
fn quick_profile_feasibility_equals_checker_verdict() {
    let report = run_quick_profile();
    let row = &report.quick_row;
    assert_eq!(row.status, PaperGridStatus::Solved);

    let instance = load_instance_from_files(&row.instance_file, GEODATA_PATH).expect("instance");
    let solver = bss_optimizer::infrastructure::HighsAssignmentSolver::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        &instance.priority_buckets,
        instance.dmax,
    )
    .with_time_limit(Some(row.solver_time_limit_seconds))
    .with_mip_gap(row.solver_mip_gap);
    let partitions =
        BalancedKMeansClusterer.partition(&instance.stations, instance.num_clusters, row.seed);
    let output = OptimizeDistrictingUseCase::new(
        &instance.stations,
        &instance.distances,
        &instance.reachability,
        instance.dmax,
        &partitions,
        &solver,
        OptimizationConfig {
            max_iterations: row.iterations_requested,
            max_stale_iterations: row.stale_iteration_limit,
            neighborhood_structure: vec![1, 2, 3],
            neighborhood_size: row.neighborhood_size,
            balance: row.balance_alpha,
            priority: row.priority_beta,
            allprior: instance.default_allprior,
            seed: row.seed,
        },
    )
    .execute(|_, _, _, _| {})
    .expect("optimizer must solve the quick cell");
    let violations = find_constraint_violations(&ConstraintCheckInput {
        solution: &output.solution,
        stations: &instance.stations,
        reachability: &instance.reachability,
        balance_ratio: row.balance_alpha,
        priority_tolerance: row.priority_beta,
        num_clusters: instance.num_clusters,
        all_priorities: instance.default_allprior,
    });

    assert_eq!(row.is_feasible, Some(violations.is_empty()));
    assert_eq!(row.violation_count, Some(violations.len()));
    assert_eq!(row.best_objective_m, Some(output.solution.total_distance.0));
}

#[test]
fn committed_report_has_one_row_per_grid_cell() {
    let report = load_committed_report();
    assert_eq!(report.rows.len(), EXPECTED_GRID_ROW_COUNT);
    for instance in EXPECTED_INSTANCES {
        for alpha in [0.2, 0.5] {
            for beta in [5, 10] {
                let matching = report
                    .rows
                    .iter()
                    .filter(|row| {
                        row.instance_file == instance
                            && (row.balance_alpha - alpha).abs() < f64::EPSILON
                            && row.priority_beta == beta
                    })
                    .count();
                assert_eq!(matching, 1, "{instance} alpha {alpha} beta {beta}");
            }
        }
    }
    for row in &report.rows {
        assert_eq!(
            row.is_feasible.is_some(),
            row.status == PaperGridStatus::Solved
        );
        assert_eq!(
            row.no_solution_within_cap,
            row.status != PaperGridStatus::Solved
        );
        if row.status == PaperGridStatus::Solved {
            assert_eq!(row.is_feasible, Some(row.violation_count == Some(0)));
        }
    }
}

#[test]
fn renderer_gives_the_same_text_twice() {
    let report = load_committed_report();
    let first = render_markdown_table(&report);
    assert_eq!(first, render_markdown_table(&report));
    assert!(first.contains("no speedup ratio is claimed"));
    assert!(first.contains("checked before each cell starts"));
    assert!(first.contains("| Time-limited solves |"));
}

#[test]
fn row_written_before_time_limited_solves_were_counted_still_reads() {
    let report = load_committed_report();
    let mut row_json = serde_json::to_value(&report.quick_row).unwrap();
    row_json
        .as_object_mut()
        .unwrap()
        .remove("time_limited_solves");
    let older_row: bss_optimizer::application::use_cases::PaperGridRow =
        serde_json::from_value(row_json).unwrap();
    assert_eq!(older_row.time_limited_solves, None);
}

#[test]
fn quick_cell_finishes_inside_the_protocol_runtime_bound() {
    let started_at = Instant::now();
    let report = run_quick_profile();
    assert!(started_at.elapsed() < Duration::from_secs(QUICK_RUNTIME_BOUND_SECONDS));
    assert_eq!(report.quick_row.status, PaperGridStatus::Solved);
}

#[test]
fn quick_cell_objective_matches_the_recording_machine() {
    let stored = load_committed_report();
    let current_machine = MachineDescription::detect();
    if !current_machine.is_same_platform_as(&stored.machine) {
        println!(
            "SKIPPED objective comparison: this machine is {}/{}, the file was recorded on {}/{}",
            current_machine.os,
            current_machine.cpu_architecture,
            stored.machine.os,
            stored.machine.cpu_architecture
        );
        return;
    }
    let fresh = run_quick_profile();
    assert_eq!(
        fresh.quick_row.best_objective_m,
        stored.quick_row.best_objective_m
    );
}

#[test]
fn stored_crate_version_equals_cargo_toml() {
    assert_eq!(
        load_committed_report().crate_version,
        env!("CARGO_PKG_VERSION"),
        "version bumped without re-running: run paper-grid --update-readme"
    );
}

#[test]
fn update_readme_twice_gives_the_same_file() {
    let directory = scratch_directory("idempotent");
    let readme = directory.join("README.md");
    std::fs::write(&readme, README_WITH_MARKERS).unwrap();
    let arguments = [
        "--from-file",
        "--out",
        COMMITTED_REPORT_PATH,
        "--update-readme",
        "--readme",
        path_text(&readme),
    ];

    assert!(run_paper_grid(&arguments).status.success());
    let after_first = std::fs::read_to_string(&readme).unwrap();
    assert!(run_paper_grid(&arguments).status.success());
    let after_second = std::fs::read_to_string(&readme).unwrap();

    assert_eq!(after_first, after_second);
    assert!(after_first.starts_with("# Title\n"));
    assert!(after_first.ends_with("\nfooter\n"));
    assert!(!after_first.contains("stale"));
    assert!(after_first.contains("| Instance |"));
}

#[test]
fn quick_run_writes_report_and_refreshes_readme_in_one_command() {
    let directory = scratch_directory("single_command");
    let out = directory.join("report.json");
    let readme = directory.join("README.md");
    std::fs::write(&readme, README_WITH_MARKERS).unwrap();

    let output = run_paper_grid(&[
        "--quick",
        "--out",
        path_text(&out),
        "--update-readme",
        "--readme",
        path_text(&readme),
    ]);

    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report = read_paper_grid_report(&out).expect("report must parse");
    assert_eq!(report.quick_row.status, PaperGridStatus::Solved);
    assert!(!std::fs::read_to_string(&readme).unwrap().contains("stale"));
}

#[test]
fn out_refuses_to_overwrite_a_foreign_file() {
    let directory = scratch_directory("foreign");
    let foreign = directory.join("notes.json");
    let original = "{\"schema\": \"something-else\", \"keep\": true}";
    std::fs::write(&foreign, original).unwrap();

    let output = run_paper_grid(&["--quick", "--out", path_text(&foreign)]);

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("refusing to overwrite"));
    assert_eq!(std::fs::read_to_string(&foreign).unwrap(), original);
}

#[test]
fn update_readme_requires_markers() {
    let directory = scratch_directory("markers");
    let readme = directory.join("README.md");
    let unmarked = "# Title\n\n<!-- paper-grid:start -->\nno end marker\n";
    std::fs::write(&readme, unmarked).unwrap();

    let output = run_paper_grid(&[
        "--from-file",
        "--out",
        COMMITTED_REPORT_PATH,
        "--update-readme",
        "--readme",
        path_text(&readme),
    ]);

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("refusing to edit"));
    assert_eq!(std::fs::read_to_string(&readme).unwrap(), unmarked);
    assert!(replace_between_markers("plain text", "x", Path::new("README.md")).is_err());
}

#[derive(Debug)]
struct NeverSolvesSolver;

impl AssignmentSolverPort for NeverSolvesSolver {
    fn solve(&self, _: &[StationIndex], _: f64, _: i32, _: bool) -> Option<DistrictingSolution> {
        None
    }
}

#[derive(Debug)]
struct NeverSolvesEnvironment;

impl PaperGridEnvironmentPort for NeverSolvesEnvironment {
    fn with_instance(
        &self,
        instance_path: &Path,
        _solver_limits: PaperGridSolverLimits,
        visit: &mut dyn FnMut(&PaperGridInstanceView<'_>),
    ) -> Result<(), PaperGridError> {
        let instance = load_instance_from_files(instance_path, GEODATA_PATH).map_err(|error| {
            PaperGridError::InstanceUnavailable {
                instance_file: instance_path.display().to_string(),
                reason: error.to_string(),
            }
        })?;
        visit(&PaperGridInstanceView {
            stations: &instance.stations,
            distances: &instance.distances,
            reachability: &instance.reachability,
            dmax: instance.dmax,
            num_clusters: instance.num_clusters,
            default_allprior: instance.default_allprior,
            solver: &NeverSolvesSolver,
        });
        Ok(())
    }
}

#[test]
fn setting_without_a_solution_is_a_row_that_says_so() {
    let mut config = PaperGridConfig::paper_profile(SHORT_SOLVER_LIMITS, Duration::from_secs(3600));
    config.instance_paths = vec![PathBuf::from("data/PT_V1.dat")];
    let results = PaperGridUseCase::new(&NeverSolvesEnvironment, &BalancedKMeansClusterer, config)
        .execute()
        .unwrap();

    assert_eq!(results.rows.len(), 4);
    for row in &results.rows {
        assert_eq!(row.status, PaperGridStatus::NoFeasibleStart);
        assert!(row.no_solution_within_cap);
        assert_eq!(row.is_feasible, None);
        assert_eq!(row.best_objective_m, None);
    }
}

#[test]
fn cells_after_the_wall_clock_cap_are_recorded_as_not_run() {
    let mut config = PaperGridConfig::paper_profile(SHORT_SOLVER_LIMITS, Duration::ZERO);
    config.instance_paths = vec![PathBuf::from("data/PT_V1.dat")];
    let results = PaperGridUseCase::new(&NeverSolvesEnvironment, &BalancedKMeansClusterer, config)
        .execute()
        .unwrap();

    assert_eq!(results.rows.len(), 4);
    assert!(results
        .rows
        .iter()
        .all(|row| row.status == PaperGridStatus::NotRunWallClockCap));
}

#[test]
fn paper_profile_follows_the_stop_rule_of_the_paper() {
    let config = PaperGridConfig::paper_profile(PaperGridSolverLimits::PAPER, Duration::MAX);

    assert_eq!(config.iterations, 300);
    assert_eq!(config.max_stale_iterations, Some(75));
    assert_eq!(
        config.solver_limits,
        PaperGridSolverLimits {
            time_limit_seconds: 10_000.0,
            mip_gap: 0.02,
        }
    );
}

#[test]
fn quick_row_records_the_stop_rule_it_ran_under() {
    let report = run_quick_profile();
    let row = &report.quick_row;

    assert_eq!(
        row.solver_mip_gap,
        Some(PaperGridSolverLimits::PAPER.mip_gap)
    );
    assert_eq!(row.stale_iteration_limit, None);
    assert_eq!(row.iterations_run, Some(1));
}
