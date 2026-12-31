use bss_optimizer::application::ports::{
    CellLayoutPort, RunRecord, RunRepositoryPort, SpatialClustererPort,
};
use bss_optimizer::application::use_cases::benchmark::BenchmarkError;
use bss_optimizer::application::use_cases::{
    BenchmarkConfig, BenchmarkUseCase, OptimizationConfig, OptimizeDistrictingUseCase,
    OptimizeError, PaperGridConfig, PaperGridRow, PaperGridSolverLimits, PaperGridUseCase,
};
use bss_optimizer::domain::ConstraintViolation;
use bss_optimizer::infrastructure::clustering::{
    BalancedKMeansClusterer, ManualGridClusterer, NaiveKMeansClusterer, PaperCellGrid,
};
use bss_optimizer::infrastructure::data_loader::load_instance_from_files;
use bss_optimizer::infrastructure::export::{
    ensure_out_path_is_writable, export_districts_geojson, has_baseline_block,
    read_original_baseline, read_paper_grid_report, read_readme_with_markers,
    render_baseline_comparison, render_markdown_table, update_readme_baseline_block,
    update_readme_file, write_paper_grid_report, HighsPaperGridEnvironment, OriginalBaseline,
    PaperGridReport, StandardRunReceipt,
};
use bss_optimizer::infrastructure::persistence::SqliteRunRepository;
use bss_optimizer::infrastructure::HighsAssignmentSolver;
use bss_optimizer::presentation::cli::{Cli, Commands, MethodArg};
use bss_optimizer::presentation::views::{
    print_banner, render_analytics_dashboard, render_benchmark_table, render_districts_table,
    render_runs_list, render_summary_table, render_sweep_table,
};
use clap::parser::ValueSource;
use clap::{CommandFactory, FromArgMatches};
use indicatif::{ProgressBar, ProgressStyle};
use std::time::Duration;

const PAPER_GRID_SUBCOMMAND_NAME: &str = "paper-grid";
const ARGUMENT_NAME_OUT: &str = "out";
const ARGUMENT_NAME_README: &str = "readme";

/// Prints the error and exits non-zero, so an infeasible setting never panics.
fn exit_on_optimize_error<T>(result: Result<T, OptimizeError>) -> T {
    result.unwrap_or_else(|error| {
        eprintln!("error: {error}");
        std::process::exit(1);
    })
}

fn exit_on_benchmark_error<T>(result: Result<T, BenchmarkError>) -> T {
    result.unwrap_or_else(|error| match error {
        BenchmarkError::ConstraintViolations { violations } => exit_with_violations(&violations),
        BenchmarkError::Optimize(optimize_error) => {
            eprintln!("error: {optimize_error}");
            std::process::exit(1);
        }
    })
}

fn exit_with_violations(violations: &[ConstraintViolation]) -> ! {
    eprintln!("Constraint check: {} violation(s)", violations.len());
    for violation in violations {
        eprintln!("{violation}");
    }
    std::process::exit(1);
}

/// One line per finished cell on stderr: a full grid takes long enough that silence reads as a hang.
fn print_paper_grid_progress(row: &PaperGridRow) {
    let describe =
        |value: Option<u64>| value.map_or_else(|| "-".to_string(), |inner| inner.to_string());
    eprintln!(
        "cell done: {} alpha {} beta {} ({:?}): {:?}, best {} m, {} iterations, {} ms",
        row.instance_file,
        row.balance_alpha,
        row.priority_beta,
        row.cell_rule,
        row.status,
        describe(row.best_objective_m.map(u64::from)),
        describe(row.iterations_run.map(|count| count as u64)),
        describe(row.runtime_ms),
    );
}

fn exit_with_message(message: &str) -> ! {
    eprintln!("error: {message}");
    std::process::exit(1);
}

fn exit_if_cluster_count_exceeds_stations(cluster_count: usize, station_count: usize) {
    if cluster_count > station_count {
        exit_with_message(&format!(
            "--clusters K = {cluster_count} is above the station count {station_count}"
        ));
    }
}

/// Every entry must be a positive whole number; nothing is dropped silently.
fn parse_sweep_cluster_counts(clusters: &str) -> Vec<usize> {
    clusters
        .split(',')
        .map(|entry| match entry.trim().parse::<usize>() {
            Ok(count) if count >= 1 => count,
            _ => exit_with_message(&format!(
                "--clusters entry '{}' in '{clusters}' is not a whole number of at least 1; expected e.g. -k 8,10,12,15",
                entry.trim()
            )),
        })
        .collect()
}

fn was_given_on_command_line(matches: &clap::ArgMatches, argument_name: &str) -> bool {
    matches
        .subcommand_matches(PAPER_GRID_SUBCOMMAND_NAME)
        .and_then(|sub_matches| sub_matches.value_source(argument_name))
        == Some(ValueSource::CommandLine)
}

fn exit_on_report_error<T>(result: Result<T, impl std::fmt::Display>) -> T {
    result.unwrap_or_else(|error| {
        eprintln!("error: {error}");
        std::process::exit(1);
    })
}

/// The stored runs of the original implementation, read before any cell runs so a bad file never costs a full grid.
/// Nothing when the README has no block for them.
fn read_baseline_for_readme(
    readme: &std::path::Path,
    baseline: &std::path::Path,
) -> Option<OriginalBaseline> {
    exit_on_report_error(has_baseline_block(readme))
        .then(|| exit_on_report_error(read_original_baseline(baseline)))
}

// Reason: CLI dispatch stays one match; Debug on paths keeps the quoted output the CLI prints today.
#[allow(clippy::too_many_lines, clippy::unnecessary_debug_formatting)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let matches = Cli::command().get_matches();
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|error| error.exit());

    match cli.command {
        Commands::Run {
            dat_path,
            geo_path,
            db_path,
            receipt_dir,
            geojson_path,
            method,
            clusters,
            iterations,
            neighborhood_size,
            solver_time_limit,
            solver_mip_gap,
            max_stale_iterations,
            neighbor_cells,
            balance,
            priority,
            allprior,
            seed,
        } => {
            print_banner();
            println!("⚡ Loading instance data from {dat_path:?}...");
            let instance = load_instance_from_files(&dat_path, &geo_path)?;
            let num_clusters = clusters.unwrap_or(instance.num_clusters);
            exit_if_cluster_count_exceeds_stations(num_clusters, instance.num_stations);
            println!(
                "✓ Loaded {} stations. Target hubs/districts: {} (fleet size K). Max radius: {}.",
                instance.num_stations, num_clusters, instance.dmax
            );
            let balance = balance.unwrap_or(instance.default_balance);
            let priority = priority.unwrap_or(instance.default_priority);
            let allprior = allprior.unwrap_or(instance.default_allprior);

            // The grid-cell rule brings its own grid, so its cells are the groups the search starts from.
            let cell_neighborhood = neighbor_cells.then(|| {
                exit_on_report_error(
                    PaperCellGrid.cell_neighborhood(&instance.stations, num_clusters),
                )
            });
            let (partition_name, partitions) = if let Some(cells) = &cell_neighborhood {
                (PaperCellGrid.layout_name(), cells.cells().to_vec())
            } else {
                // Dependency Injection: Select Clusterer Adapter
                let clusterer: Box<dyn SpatialClustererPort> = match method {
                    MethodArg::Balanced => Box::new(BalancedKMeansClusterer),
                    MethodArg::Kmeans => Box::new(NaiveKMeansClusterer),
                    MethodArg::Grid => Box::new(ManualGridClusterer),
                };
                (
                    clusterer.algorithm_name(),
                    clusterer.partition(&instance.stations, num_clusters, seed),
                )
            };
            println!("⚡ Running spatial partitioning: {partition_name}...");

            // The rule narrows reachability once, so solver, search and checker all read the same pairs.
            let restricted_reachability = cell_neighborhood
                .as_ref()
                .map(|cells| instance.reachability.restricted_to_neighbor_cells(cells));
            let reachability = restricted_reachability
                .as_ref()
                .unwrap_or(&instance.reachability);
            if neighbor_cells {
                println!(
                    "✓ Grid-cell rule of the paper: {} of {} reachable pairs stay allowed.",
                    reachability.pair_count(),
                    instance.reachability.pair_count()
                );
            }

            // Dependency Injection: Solver Adapter (Sparse HiGHS without nested loops!)
            let solver = HighsAssignmentSolver::new(
                &instance.stations,
                &instance.distances,
                reachability,
                &instance.priority_buckets,
                instance.dmax,
            )
            .with_time_limit(solver_time_limit)
            .with_mip_gap(solver_mip_gap);

            let config = OptimizationConfig {
                max_iterations: iterations,
                max_stale_iterations,
                neighborhood_structure: vec![1, 2, 3],
                neighborhood_size,
                balance,
                priority,
                allprior,
                seed,
            };

            let pb = ProgressBar::new(iterations as u64);
            pb.set_style(
                ProgressStyle::default_bar()
                    .template("{spinner:.green} [{elapsed_precise}] [{bar:40.cyan/blue}] {pos}/{len} iter | Best: {msg}")?
                    .progress_chars("#>-"),
            );

            let pb_clone = pb.clone();
            let use_case = OptimizeDistrictingUseCase::new(
                &instance.stations,
                &instance.distances,
                reachability,
                instance.dmax,
                &partitions,
                &solver,
                config,
            )
            .with_cell_neighborhood(cell_neighborhood.as_ref());

            let output = exit_on_optimize_error(use_case.execute(
                move |iter, _total, best_dist, improved| {
                    pb_clone.set_position(iter as u64);
                    let tag = if improved {
                        " \x1b[32m▲ (Improved!)\x1b[0m"
                    } else {
                        ""
                    };
                    pb_clone.set_message(format!("{} m{}", best_dist.0, tag));
                },
            ));
            pb.finish_with_message(format!("Final FO: {}", output.solution.total_distance));

            println!("\n\x1b[1;33m>>> OPTIMIZATION COMPLETED SUCCESSFULLY <<<\x1b[0m\n");

            // 1. Render District Breakdown Table
            render_districts_table(&output.solution);

            // 2. Render Overall Summary Table
            render_summary_table(
                output.initial_objective.0,
                output.solution.total_distance.0,
                output.num_improvements,
                output.solution.avg_radius,
                output.solution.max_radius.0,
                output.runtime_ms,
            );

            // 3. Save to SQLite Repository
            let mut repo = SqliteRunRepository::open(&db_path)?;
            let run_record = RunRecord {
                instance_name: &instance.name,
                num_stations: instance.num_stations,
                num_clusters,
                method_name: if neighbor_cells {
                    partition_name
                } else {
                    method.display_name()
                },
                balance_ratio: balance,
                priority_tolerance: priority,
                iterations_limit: iterations,
                neighborhood_size,
                seed,
                initial_objective: output.initial_objective.0,
                best_objective: output.solution.total_distance.0,
                num_improvements: output.num_improvements,
                runtime_ms: output.runtime_ms,
                solution: &output.solution,
                iterations: &output.iterations,
            };

            let run_id = repo.save_run(&run_record)?;
            println!(
                "\n\x1b[32m✓ Saved execution receipt to SQLite database:\x1b[0m {db_path:?} (Run ID: {run_id})"
            );

            // 4. Save JSON Execution Receipt
            let receipt = StandardRunReceipt::build(run_id, &run_record);
            let receipt_filename = format!("receipt_run_{run_id:04}.json");
            let receipt_path = receipt_dir.join(receipt_filename);
            receipt.save_to_file(&receipt_path)?;
            println!("\x1b[32m✓ Generated JSON execution receipt:\x1b[0m {receipt_path:?}");

            // 5. Export GeoJSON Interactive Map
            export_districts_geojson(
                &instance.stations,
                &output.solution,
                &instance.distances,
                &geojson_path,
            )?;
            println!(
                "\x1b[32m✓ Exported interactive GeoJSON map:\x1b[0m {geojson_path:?} (Ready for geojson.io)"
            );

            if output.constraint_violations.is_empty() {
                println!("Constraint check: feasible (alpha {balance}, beta {priority})");
                if neighbor_cells {
                    println!(
                        "Grid-cell rule: every station is in the grid cell of its hub or in a cell beside it"
                    );
                }
            } else {
                exit_with_violations(&output.constraint_violations);
            }
            if output.time_limited_solves > 0 {
                println!(
                    "Solver time limit: {} assignment models stopped at the time limit, so the objective depends on machine speed and load",
                    output.time_limited_solves
                );
            }
        }

        Commands::List { db_path } => {
            print_banner();
            let repo = SqliteRunRepository::open(&db_path)?;
            let runs = repo.list_runs()?;
            render_runs_list(&runs);
        }

        Commands::Sweep {
            dat_path,
            geo_path,
            db_path,
            method,
            clusters,
            iterations,
            balance,
            priority,
        } => {
            print_banner();
            let k_values = parse_sweep_cluster_counts(&clusters);

            println!("⚡ Loading instance data from {dat_path:?}...");
            let instance = load_instance_from_files(&dat_path, &geo_path)?;
            for &k in &k_values {
                exit_if_cluster_count_exceeds_stations(k, instance.num_stations);
            }
            println!(
                "⚡ Running parametric sweep across K = {:?} districts ({} stations, max radius {})...",
                k_values, instance.num_stations, instance.dmax
            );
            let balance = balance.unwrap_or(instance.default_balance);
            let priority = priority.unwrap_or(instance.default_priority);

            let clusterer: Box<dyn SpatialClustererPort> = match method {
                MethodArg::Balanced => Box::new(BalancedKMeansClusterer),
                MethodArg::Kmeans => Box::new(NaiveKMeansClusterer),
                MethodArg::Grid => Box::new(ManualGridClusterer),
            };

            let solver = HighsAssignmentSolver::new(
                &instance.stations,
                &instance.distances,
                &instance.reachability,
                &instance.priority_buckets,
                instance.dmax,
            );

            let mut repo = SqliteRunRepository::open(&db_path)?;
            let mut sweep_results = Vec::new();

            let total_steps = k_values.len();
            let sweep_pb = ProgressBar::new(total_steps as u64);
            sweep_pb.set_style(
                ProgressStyle::default_bar()
                    .template("{spinner:.green} [{elapsed_precise}] [{bar:40.yellow/blue}] {pos}/{len} K evaluations | Current: {msg}")?
                    .progress_chars("#>-"),
            );

            for &k in &k_values {
                sweep_pb.set_message(format!("K = {k} districts"));
                let partitions = clusterer.partition(&instance.stations, k, 42);

                let config = OptimizationConfig {
                    max_iterations: iterations,
                    max_stale_iterations: None,
                    neighborhood_structure: vec![1, 2, 3],
                    neighborhood_size: 3,
                    balance,
                    priority,
                    allprior: instance.default_allprior,
                    seed: 42,
                };

                let use_case = OptimizeDistrictingUseCase::new(
                    &instance.stations,
                    &instance.distances,
                    &instance.reachability,
                    instance.dmax,
                    &partitions,
                    &solver,
                    config,
                );

                let output = exit_on_optimize_error(use_case.execute(|_, _, _, _| {}));
                if !output.constraint_violations.is_empty() {
                    exit_with_violations(&output.constraint_violations);
                }

                // Persist run in SQLite
                let run_record = RunRecord {
                    instance_name: &instance.name,
                    num_stations: instance.num_stations,
                    num_clusters: k,
                    method_name: method.display_name(),
                    balance_ratio: balance,
                    priority_tolerance: priority,
                    iterations_limit: iterations,
                    neighborhood_size: 3,
                    seed: 42,
                    initial_objective: output.initial_objective.0,
                    best_objective: output.solution.total_distance.0,
                    num_improvements: output.num_improvements,
                    runtime_ms: output.runtime_ms,
                    solution: &output.solution,
                    iterations: &output.iterations,
                };
                let _ = repo.save_run(&run_record)?;

                sweep_results.push((
                    k,
                    output.solution.total_distance.0,
                    output.solution.avg_radius,
                    output.solution.max_radius,
                    output.runtime_ms,
                ));

                sweep_pb.inc(1);
            }
            sweep_pb.finish_with_message("Sweep completed!");

            render_sweep_table(&sweep_results);
            println!(
                "\x1b[32m✓ Recorded all {total_steps} sweep runs to SQLite:\x1b[0m {db_path:?}"
            );
            println!("\x1b[36mTip: Run 'bss-optimizer analyze' to view the computed Pareto scaling curve & strategic hubs!\x1b[0m\n");
        }

        Commands::Analyze { db_path } => {
            print_banner();
            let repo = SqliteRunRepository::open(&db_path)?;
            let curve = repo.get_scaling_curve()?;
            let top_hubs = repo.get_top_strategic_hubs(15)?;
            render_analytics_dashboard(&curve, &top_hubs);
        }

        Commands::Benchmark {
            dat_path,
            geo_path,
            iterations,
            runs,
        } => {
            print_banner();
            println!(
                "⚡ Running benchmark across clustering methods ({runs} runs x {iterations} iters)..."
            );
            let instance = load_instance_from_files(&dat_path, &geo_path)?;
            let balance = instance.default_balance;
            let priority = instance.default_priority;
            let allprior = instance.default_allprior;

            let solver = HighsAssignmentSolver::new(
                &instance.stations,
                &instance.distances,
                &instance.reachability,
                &instance.priority_buckets,
                instance.dmax,
            );

            let clusterers: Vec<&dyn SpatialClustererPort> = vec![
                &BalancedKMeansClusterer,
                &NaiveKMeansClusterer,
                &ManualGridClusterer,
            ];

            let benchmark_use_case = BenchmarkUseCase::new(
                &instance.stations,
                &instance.distances,
                &instance.reachability,
                instance.dmax,
                instance.num_clusters,
                &solver,
                BenchmarkConfig {
                    balance,
                    priority,
                    allprior,
                },
            );

            let benchmark_rows =
                exit_on_benchmark_error(benchmark_use_case.execute(&clusterers, runs, iterations));
            render_benchmark_table(&benchmark_rows);
        }

        Commands::PaperGrid {
            out,
            geo_path,
            quick,
            solver_time_limit,
            solver_mip_gap,
            wall_clock_cap_seconds,
            from_file,
            update_readme,
            readme,
            baseline,
        } => {
            // Refusals come before the run so a bad path never costs a full grid.
            if quick && !was_given_on_command_line(&matches, ARGUMENT_NAME_OUT) {
                exit_with_message(
                    "--quick would replace the stored report at the default --out; pass --out explicitly",
                );
            }
            if quick && update_readme && !was_given_on_command_line(&matches, ARGUMENT_NAME_README)
            {
                exit_with_message(
                    "--quick with --update-readme would replace the stored table in the default --readme; pass --readme explicitly",
                );
            }
            if !from_file {
                exit_on_report_error(ensure_out_path_is_writable(&out));
            }
            if update_readme {
                exit_on_report_error(read_readme_with_markers(&readme));
            }
            let original_baseline = update_readme
                .then(|| read_baseline_for_readme(&readme, &baseline))
                .flatten();

            let report = if from_file {
                exit_on_report_error(read_paper_grid_report(&out))
            } else {
                let solver_limits = PaperGridSolverLimits {
                    time_limit_seconds: solver_time_limit,
                    mip_gap: solver_mip_gap,
                };
                let config = if quick {
                    PaperGridConfig::quick_profile(solver_limits)
                } else {
                    PaperGridConfig::paper_profile(
                        solver_limits,
                        Duration::from_secs(wall_clock_cap_seconds),
                    )
                };
                let environment = HighsPaperGridEnvironment::new(geo_path);
                let results = PaperGridUseCase::new(&environment, &BalancedKMeansClusterer, config)
                    .with_cell_layout(Some(&PaperCellGrid))
                    .execute_with_progress(&mut print_paper_grid_progress)
                    .unwrap_or_else(|error| {
                        eprintln!("error: {error}");
                        std::process::exit(1);
                    });
                let report = PaperGridReport::from_results(results, wall_clock_cap_seconds);
                exit_on_report_error(write_paper_grid_report(&report, &out));
                println!("Wrote {} rows to {}", report.rows.len(), out.display());
                report
            };

            if update_readme {
                exit_on_report_error(update_readme_file(&readme, &render_markdown_table(&report)));
                println!("Updated the paper-grid table in {}", readme.display());
            }
            if let Some(original_baseline) = &original_baseline {
                exit_on_report_error(update_readme_baseline_block(
                    &readme,
                    &render_baseline_comparison(&report, original_baseline),
                ));
                println!(
                    "Updated the comparison with the original implementation in {}",
                    readme.display()
                );
            }
        }
    }

    Ok(())
}
