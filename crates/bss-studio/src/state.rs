use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use bss_domain::{ConstraintViolation, DistanceMatrix, DistrictingSolution, Meters, Station};
use bss_engine::application::ports::{CellLayoutPort, SpatialClustererPort};
use bss_engine::application::use_cases::{
    prepare_partition_and_reachability, OptimizationConfig, OptimizeDistrictingUseCase,
    OptimizeError,
};
use bss_engine::infrastructure::clustering::{
    BalancedKMeansClusterer, ManualGridClusterer, NaiveKMeansClusterer, PaperCellGrid,
};
use bss_engine::infrastructure::data_loader::{load_instance_from_files, ParsedInstance};
use bss_engine::infrastructure::export::benchmark_report::{
    read_paper_grid_report, PaperGridReport,
};
use bss_engine::infrastructure::export::export_districts_geojson;
use bss_engine::infrastructure::export::original_baseline::{
    match_baseline_settings, read_original_baseline, BaselineComparisonRow, OriginalBaseline,
};
use bss_engine::infrastructure::solver::HighsAssignmentSolver;

/// Fixed `GeoJSON` export filename written inside the workspace root.
pub const STUDIO_GEOJSON_FILENAME: &str = "districts_studio.geojson";

/// Relative paths of the stored benchmark JSON artifacts.
pub const PAPER_GRID_REL_PATH: &str = "benchmarks/paper-grid.json";
pub const ORIGINAL_BASELINE_REL_PATH: &str = "benchmarks/original-2020-baseline.json";

/// Honest side-by-side methodology statement shown in the Benchmark Explorer.
pub const METHODOLOGY_NOTE: &str = "The 2020 original runs (rVNS in Julia, assignment models solved by Gurobi at default settings, 8 threads) and this repository (Rust, HiGHS via good_lp with a 2% MIP gap and a 75-iteration stale stop, all CPU cores) differ in machine, solver, and stopping rule. Numbers stand side by side with no derived ratios.";

/// Resolves the repository workspace root containing `data/` and `benchmarks/`.
///
/// Checks `./data/Ins_PT_452_15.dat` first, then falls back to the Cargo workspace
/// root derived from `CARGO_MANIFEST_DIR` so `bss-studio` works from any CWD.
#[must_use]
pub fn resolve_workspace_root() -> PathBuf {
    let local = PathBuf::from(".");
    if local
        .join(InstanceChoice::Ecobici452.dat_rel_path())
        .is_file()
    {
        return local;
    }

    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .map_or(local, Path::to_path_buf)
}

/// Curated ECOBICI benchmark instances bundled in `data/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InstanceChoice {
    #[default]
    Ecobici452,
    PtV1,
    PtV2,
}

impl InstanceChoice {
    /// All available instance choices in display order.
    pub const ALL: [Self; 3] = [Self::Ecobici452, Self::PtV1, Self::PtV2];

    /// Short button label for the sidebar selector.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ecobici452 => "CDMX 452",
            Self::PtV1 => "V1 224",
            Self::PtV2 => "V2 228",
        }
    }

    /// Descriptive instance name.
    #[must_use]
    pub const fn description(self) -> &'static str {
        match self {
            Self::Ecobici452 => "ECOBICI Whole System (452 stations)",
            Self::PtV1 => "ECOBICI West Half V1 (224 stations)",
            Self::PtV2 => "ECOBICI East Half V2 (228 stations)",
        }
    }

    /// Relative path to the `.dat` instance file from the workspace root.
    #[must_use]
    pub const fn dat_rel_path(self) -> &'static str {
        match self {
            Self::Ecobici452 => "data/Ins_PT_452_15.dat",
            Self::PtV1 => "data/PT_V1.dat",
            Self::PtV2 => "data/PT_V2.dat",
        }
    }

    /// Relative path to the shared station coordinates file.
    #[must_use]
    pub const fn geodata_rel_path() -> &'static str {
        "data/geodata.txt"
    }

    /// Default district count `K` for this instance.
    #[must_use]
    pub const fn default_num_clusters(self) -> usize {
        match self {
            Self::Ecobici452 => 15,
            Self::PtV1 | Self::PtV2 => 7,
        }
    }
}

/// Initial spatial partitioning strategy used by the solver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClusterMethod {
    #[default]
    Balanced,
    Kmeans,
    Grid,
}

impl ClusterMethod {
    /// All clustering methods in display order.
    pub const ALL: [Self; 3] = [Self::Balanced, Self::Kmeans, Self::Grid];

    /// Short display label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Balanced => "Balanced",
            Self::Kmeans => "K-Means",
            Self::Grid => "Grid",
        }
    }
}

/// Complete optimization parameter set configured in the Live Studio sidebar.
#[derive(Debug, Clone, PartialEq)]
pub struct RunParams {
    pub instance: InstanceChoice,
    pub num_clusters: usize,
    pub balance_alpha: f64,
    pub priority_beta: i32,
    pub all_priorities: bool,
    pub neighbor_cells: bool,
    pub method: ClusterMethod,
    pub max_iterations: usize,
    pub neighborhood_size: usize,
    pub solver_time_limit_secs: f64,
    pub solver_mip_gap: f64,
    pub seed: u64,
}

impl Default for RunParams {
    fn default() -> Self {
        STUDIO_PRESETS[0].params.clone()
    }
}

/// Named parameter preset displayed as quick-select pills in the sidebar.
#[derive(Debug, Clone)]
pub struct StudioPreset {
    pub name: &'static str,
    pub subtitle: &'static str,
    pub params: RunParams,
}

/// Curated presets for live interactive demonstrations.
pub const STUDIO_PRESETS: [StudioPreset; 4] = [
    StudioPreset {
        name: "CDMX 452 Showcase",
        subtitle: "452 stations • K=15 • Balanced",
        params: RunParams {
            instance: InstanceChoice::Ecobici452,
            num_clusters: 15,
            balance_alpha: 0.35,
            priority_beta: 5,
            all_priorities: false,
            neighbor_cells: false,
            method: ClusterMethod::Balanced,
            max_iterations: 12,
            neighborhood_size: 3,
            solver_time_limit_secs: 3.0,
            solver_mip_gap: 0.02,
            seed: 42,
        },
    },
    StudioPreset {
        name: "Paper Neighbour-Cells",
        subtitle: "452 stations • K=15 • Grid cells",
        params: RunParams {
            instance: InstanceChoice::Ecobici452,
            num_clusters: 15,
            balance_alpha: 0.20,
            priority_beta: 5,
            all_priorities: false,
            neighbor_cells: true,
            method: ClusterMethod::Balanced,
            max_iterations: 15,
            neighborhood_size: 3,
            solver_time_limit_secs: 5.0,
            solver_mip_gap: 0.02,
            seed: 42,
        },
    },
    StudioPreset {
        name: "Strict Balance (α=0.2)",
        subtitle: "452 stations • K=15 • 25 iters",
        params: RunParams {
            instance: InstanceChoice::Ecobici452,
            num_clusters: 15,
            balance_alpha: 0.20,
            priority_beta: 5,
            all_priorities: false,
            neighbor_cells: false,
            method: ClusterMethod::Balanced,
            max_iterations: 25,
            neighborhood_size: 3,
            solver_time_limit_secs: 8.0,
            solver_mip_gap: 0.02,
            seed: 42,
        },
    },
    StudioPreset {
        name: "Compact V1 (224)",
        subtitle: "224 stations • K=7 • Quick solve",
        params: RunParams {
            instance: InstanceChoice::PtV1,
            num_clusters: 7,
            balance_alpha: 0.20,
            priority_beta: 5,
            all_priorities: false,
            neighbor_cells: false,
            method: ClusterMethod::Balanced,
            max_iterations: 20,
            neighborhood_size: 3,
            solver_time_limit_secs: 5.0,
            solver_mip_gap: 0.02,
            seed: 42,
        },
    },
];

/// Single point along the solver's convergence trajectory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConvergencePoint {
    pub iteration: usize,
    pub best_distance_m: u32,
    pub improved: bool,
}

/// Snapshot published from the background solver thread to the UI.
#[derive(Debug, Clone)]
pub struct LiveRunSnapshot {
    pub run_id: u64,
    pub iteration: usize,
    pub max_iterations: usize,
    pub initial_objective: Meters,
    pub best_objective: Meters,
    pub improved: bool,
    pub num_improvements: usize,
    pub elapsed_ms: u64,
    pub solution: Arc<DistrictingSolution>,
    pub convergence: Vec<ConvergencePoint>,
    pub violations: Vec<ConstraintViolation>,
    pub is_final: bool,
    pub cancelled: bool,
}

/// Final outcome emitted once by a solver worker thread upon completion.
#[derive(Debug, Clone)]
pub enum RunOutcome {
    Finished(LiveRunSnapshot),
    CancelledBeforeStart { elapsed_ms: u64 },
    Failed(String),
}

/// High-level lifecycle state of the optimizer displayed in the UI.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SolverStatus {
    #[default]
    Idle,
    Loading,
    Running {
        run_id: u64,
        iteration: usize,
        max_iterations: usize,
    },
    Completed {
        elapsed_ms: u64,
        improvements: usize,
    },
    Cancelled {
        elapsed_ms: u64,
    },
    Error(String),
}

/// Capacity-1 coalescing snapshot channel.
///
/// Rapid solver updates overwrite the pending slot and trigger at most one
/// non-blocking wakeup token (`try_send(())`), preventing unbounded UI queues.
#[derive(Debug, Clone)]
pub struct LatestSnapshotChannel<T> {
    latest: Arc<Mutex<Option<T>>>,
    tx: async_channel::Sender<()>,
    rx: async_channel::Receiver<()>,
}

impl<T> Default for LatestSnapshotChannel<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> LatestSnapshotChannel<T> {
    /// Creates an empty coalescing snapshot channel.
    #[must_use]
    pub fn new() -> Self {
        let (tx, rx) = async_channel::bounded(1);
        Self {
            latest: Arc::new(Mutex::new(None)),
            tx,
            rx,
        }
    }

    /// Stores `value` as the freshest snapshot and queues a non-blocking wakeup.
    pub fn publish(&self, value: T) {
        if let Ok(mut guard) = self.latest.lock() {
            *guard = Some(value);
        }
        // Capacity-1 wakeup channel: if a wakeup is already queued, drop the duplicate signal.
        let _ = self.tx.try_send(());
    }

    /// Clears any unconsumed snapshot still waiting in the slot.
    pub fn clear(&self) {
        if let Ok(mut guard) = self.latest.lock() {
            *guard = None;
        }
        while self.rx.try_recv().is_ok() {}
    }

    /// Awaits the next wakeup signal and returns the freshest available snapshot.
    pub async fn recv(&self) -> Option<T> {
        loop {
            self.rx.recv().await.ok()?;
            if let Ok(mut guard) = self.latest.lock() {
                if let Some(value) = guard.take() {
                    return Some(value);
                }
            }
        }
    }
}

/// Loaded ECOBICI instance ready for both map rendering and optimization.
#[derive(Debug, Clone)]
pub struct LoadedInstance {
    pub choice: InstanceChoice,
    pub stations: Arc<Vec<Station>>,
    pub parsed: Arc<ParsedInstance>,
}

impl LoadedInstance {
    /// Loads the `.dat` and `geodata.txt` files for `choice` under `workspace_root`.
    pub fn load(workspace_root: &Path, choice: InstanceChoice) -> Result<Self, String> {
        let dat_path = workspace_root.join(choice.dat_rel_path());
        let geo_path = workspace_root.join(InstanceChoice::geodata_rel_path());
        let parsed = load_instance_from_files(&dat_path, &geo_path)
            .map_err(|err| format!("Failed to load {}: {err}", choice.label()))?;
        let stations = Arc::new(parsed.stations.clone());
        Ok(Self {
            choice,
            stations,
            parsed: Arc::new(parsed),
        })
    }
}

/// Thread-safe run controller managing monotonic `run_id`s, cancellation,
/// background worker threads, and coalesced progress snapshots.
#[derive(Debug)]
pub struct SolverController {
    active_run_id: u64,
    active_cancel: Option<Arc<AtomicBool>>,
    snapshot_channel: LatestSnapshotChannel<LiveRunSnapshot>,
}

impl Default for SolverController {
    fn default() -> Self {
        Self::new()
    }
}

impl SolverController {
    /// Creates a new idle [`SolverController`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            active_run_id: 0,
            active_cancel: None,
            snapshot_channel: LatestSnapshotChannel::new(),
        }
    }

    /// Returns a clone of the coalescing snapshot channel for the UI listener task.
    #[must_use]
    pub fn snapshot_channel(&self) -> LatestSnapshotChannel<LiveRunSnapshot> {
        self.snapshot_channel.clone()
    }

    /// Returns the currently active monotonic run identifier.
    #[must_use]
    pub const fn active_run_id(&self) -> u64 {
        self.active_run_id
    }

    /// Signals cancellation for the active run, if any.
    pub fn cancel_active(&mut self) {
        if let Some(flag) = self.active_cancel.as_ref() {
            flag.store(true, Ordering::Relaxed);
        }
    }

    /// Returns `true` iff `snapshot` belongs to the currently active run.
    #[must_use]
    pub const fn accept_snapshot(&self, snapshot: &LiveRunSnapshot) -> bool {
        snapshot.run_id == self.active_run_id
    }

    /// Returns `true` iff `run_id` matches the currently active run.
    #[must_use]
    pub const fn accept_run_id(&self, run_id: u64) -> bool {
        run_id == self.active_run_id
    }

    /// Cancels any previous run, increments `active_run_id`, and spawns a
    /// background `std::thread` running the optimizer without blocking GPUI.
    pub fn start_run(
        &mut self,
        instance: Arc<ParsedInstance>,
        params: RunParams,
    ) -> (u64, async_channel::Receiver<RunOutcome>) {
        self.cancel_active();
        self.active_run_id += 1;
        let run_id = self.active_run_id;
        self.snapshot_channel.clear();

        let cancel_flag = Arc::new(AtomicBool::new(false));
        self.active_cancel = Some(Arc::clone(&cancel_flag));

        let (done_tx, done_rx) = async_channel::bounded(1);
        let channel = self.snapshot_channel.clone();

        if params.num_clusters == 0 || params.num_clusters > instance.num_stations {
            let _ = done_tx.try_send(RunOutcome::Failed(format!(
                "District count K={} must be between 1 and {} stations.",
                params.num_clusters, instance.num_stations
            )));
            return (run_id, done_rx);
        }

        std::thread::spawn(move || {
            let outcome = execute_worker_run(run_id, &instance, &params, &cancel_flag, &channel);
            let _ = done_tx.try_send(outcome);
        });

        (run_id, done_rx)
    }
}

fn execute_worker_run(
    run_id: u64,
    instance: &ParsedInstance,
    params: &RunParams,
    cancel_flag: &AtomicBool,
    channel: &LatestSnapshotChannel<LiveRunSnapshot>,
) -> RunOutcome {
    let started = Instant::now();
    let balanced = BalancedKMeansClusterer;
    let kmeans = NaiveKMeansClusterer;
    let grid = ManualGridClusterer;

    let clusterer: &dyn SpatialClustererPort = match params.method {
        ClusterMethod::Balanced => &balanced,
        ClusterMethod::Kmeans => &kmeans,
        ClusterMethod::Grid => &grid,
    };

    let cell_grid = PaperCellGrid;
    let cell_layout: Option<&dyn CellLayoutPort> = params.neighbor_cells.then_some(&cell_grid);

    let prepared = match prepare_partition_and_reachability(
        &instance.stations,
        &instance.reachability,
        params.num_clusters,
        params.seed,
        clusterer,
        cell_layout,
    ) {
        Ok(prep) => prep,
        Err(err) => return RunOutcome::Failed(err.to_string()),
    };

    if prepared.partitions.is_empty() || prepared.partitions.iter().any(Vec::is_empty) {
        return RunOutcome::Failed(format!(
            "Partitioning produced an empty cluster for K={}; try a smaller K or a different clustering method.",
            params.num_clusters
        ));
    }

    let effective_reach = prepared.effective_reachability(&instance.reachability);
    run_observable_solve(
        run_id,
        instance,
        params,
        effective_reach,
        &prepared.partitions,
        prepared.cell_neighborhood.as_ref(),
        cancel_flag,
        channel,
        started,
    )
}

#[allow(clippy::too_many_arguments)]
fn run_observable_solve(
    run_id: u64,
    instance: &ParsedInstance,
    params: &RunParams,
    effective_reach: &bss_domain::ReachabilityMap,
    partitions: &[Vec<bss_domain::StationIndex>],
    cell_neighborhood: Option<&bss_domain::CellNeighborhood>,
    cancel_flag: &AtomicBool,
    channel: &LatestSnapshotChannel<LiveRunSnapshot>,
    started: Instant,
) -> RunOutcome {
    let solver = HighsAssignmentSolver::new(
        &instance.stations,
        &instance.distances,
        effective_reach,
        &instance.priority_buckets,
        instance.dmax,
    )
    .with_time_limit(Some(params.solver_time_limit_secs.max(0.5)))
    .with_mip_gap(Some(params.solver_mip_gap.clamp(0.0, 0.5)));

    let config = OptimizationConfig {
        max_iterations: params.max_iterations.max(1),
        max_stale_iterations: None,
        neighborhood_structure: vec![1, 2, 3],
        neighborhood_size: params.neighborhood_size.max(1),
        balance: params.balance_alpha,
        priority: params.priority_beta,
        allprior: params.all_priorities,
        seed: params.seed,
    };

    let use_case = OptimizeDistrictingUseCase::new(
        &instance.stations,
        &instance.distances,
        effective_reach,
        instance.dmax,
        partitions,
        &solver,
        config,
    )
    .with_cell_neighborhood(cell_neighborhood);

    let mut convergence = Vec::with_capacity(params.max_iterations + 1);
    let result = use_case.execute_observable(Some(cancel_flag), |progress| {
        convergence.push(ConvergencePoint {
            iteration: progress.iteration,
            best_distance_m: progress.best_objective.0,
            improved: progress.improved,
        });

        let snapshot = LiveRunSnapshot {
            run_id,
            iteration: progress.iteration,
            max_iterations: progress.max_iterations,
            initial_objective: progress.initial_objective,
            best_objective: progress.best_objective,
            improved: progress.improved,
            num_improvements: progress.num_improvements,
            elapsed_ms: progress.elapsed_ms,
            solution: Arc::new(progress.best_solution.clone()),
            convergence: convergence.clone(),
            violations: Vec::new(),
            is_final: false,
            cancelled: false,
        };
        channel.publish(snapshot);
    });

    let elapsed_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    match result {
        Ok(output) => {
            let was_cancelled = cancel_flag.load(Ordering::Relaxed);
            let final_iter = output.iterations.last().map_or(0, |entry| entry.iteration);
            let final_snapshot = LiveRunSnapshot {
                run_id,
                iteration: final_iter,
                max_iterations: params.max_iterations.max(1),
                initial_objective: output.initial_objective,
                best_objective: output.solution.total_distance,
                improved: output.num_improvements > 0,
                num_improvements: output.num_improvements,
                elapsed_ms: output.runtime_ms,
                solution: Arc::new(output.solution),
                convergence,
                violations: output.constraint_violations,
                is_final: true,
                cancelled: was_cancelled,
            };
            channel.publish(final_snapshot.clone());
            RunOutcome::Finished(final_snapshot)
        }
        Err(OptimizeError::Cancelled) => RunOutcome::CancelledBeforeStart { elapsed_ms },
        Err(err) => RunOutcome::Failed(err.to_string()),
    }
}

/// Writes the current districting solution strictly to `<workspace_root>/districts_studio.geojson`.
pub fn export_studio_geojson(
    workspace_root: &Path,
    stations: &[Station],
    solution: &DistrictingSolution,
    distances: &DistanceMatrix,
) -> Result<PathBuf, String> {
    let target = workspace_root.join(STUDIO_GEOJSON_FILENAME);
    export_districts_geojson(stations, solution, distances, &target)
        .map_err(|err| format!("Failed to export {}: {err}", target.display()))?;
    Ok(target)
}

/// Side-by-side benchmark comparison data loaded from `benchmarks/*.json`.
#[derive(Debug, Clone)]
pub struct BenchmarkExplorerData {
    pub report: PaperGridReport,
    pub baseline: OriginalBaseline,
    pub rows: Vec<BaselineComparisonRow>,
}

impl BenchmarkExplorerData {
    /// Reads `benchmarks/paper-grid.json` and `benchmarks/original-2020-baseline.json`
    /// under `workspace_root` without panicking on missing or malformed files.
    pub fn load_from_workspace(workspace_root: &Path) -> Result<Self, String> {
        let grid_path = workspace_root.join(PAPER_GRID_REL_PATH);
        let baseline_path = workspace_root.join(ORIGINAL_BASELINE_REL_PATH);
        let report = read_paper_grid_report(&grid_path).map_err(|err| err.to_string())?;
        let baseline = read_original_baseline(&baseline_path).map_err(|err| err.to_string())?;
        let rows = match_baseline_settings(&report, &baseline);
        Ok(Self {
            report,
            baseline,
            rows,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dummy_snapshot(run_id: u64, iter: usize, dist: u32) -> LiveRunSnapshot {
        LiveRunSnapshot {
            run_id,
            iteration: iter,
            max_iterations: 10,
            initial_objective: Meters(200_000),
            best_objective: Meters(dist),
            improved: true,
            num_improvements: iter,
            elapsed_ms: 10,
            solution: Arc::new(DistrictingSolution {
                total_distance: Meters(dist),
                hubs: Vec::new(),
                assignments: Vec::new(),
                districts: Vec::new(),
                avg_radius: 0.0,
                max_radius: Meters(0),
            }),
            convergence: Vec::new(),
            violations: Vec::new(),
            is_final: false,
            cancelled: false,
        }
    }

    #[test]
    fn studio_presets_have_valid_parameters() {
        assert_eq!(STUDIO_PRESETS.len(), 4);
        for preset in &STUDIO_PRESETS {
            assert_ne!(preset.name, "");
            assert!(preset.params.num_clusters >= 1);
            assert!(preset.params.balance_alpha > 0.0);
            assert!(preset.params.priority_beta >= 0);
            assert!(preset.params.max_iterations >= 1);
            assert!(preset.params.neighborhood_size >= 1);
            assert!(preset.params.solver_time_limit_secs > 0.0);
            assert!((0.0..=1.0).contains(&preset.params.solver_mip_gap));
        }
        assert!((STUDIO_PRESETS[0].params.balance_alpha - 0.35).abs() < 1e-9);
        assert!((STUDIO_PRESETS[1].params.balance_alpha - 0.20).abs() < 1e-9);
        assert!((STUDIO_PRESETS[2].params.balance_alpha - 0.20).abs() < 1e-9);
    }

    #[test]
    fn resolve_workspace_root_locates_data_and_benchmarks() {
        let root = resolve_workspace_root();
        assert!(root
            .join(InstanceChoice::Ecobici452.dat_rel_path())
            .is_file());
        assert!(root.join(InstanceChoice::PtV1.dat_rel_path()).is_file());
        assert!(root.join(InstanceChoice::PtV2.dat_rel_path()).is_file());
        assert!(root.join(InstanceChoice::geodata_rel_path()).is_file());
        assert!(root.join(PAPER_GRID_REL_PATH).is_file());
        assert!(root.join(ORIGINAL_BASELINE_REL_PATH).is_file());
    }

    #[test]
    fn latest_snapshot_channel_coalesces_to_newest_value() {
        let channel = LatestSnapshotChannel::new();
        channel.publish(1_u32);
        channel.publish(2_u32);
        channel.publish(3_u32);

        let guard = channel.latest.lock().expect("mutex not poisoned");
        assert_eq!(*guard, Some(3_u32));
        drop(guard);

        // Drain the single coalesced wakeup token.
        assert_eq!(channel.rx.try_recv(), Ok(()));
        assert!(channel.rx.try_recv().is_err());
    }

    #[test]
    fn solver_controller_rejects_stale_run_ids_and_flips_cancel() {
        let mut controller = SolverController::new();
        let root = resolve_workspace_root();
        let instance = LoadedInstance::load(&root, InstanceChoice::PtV1).expect("load V1");

        let mut fast_params = STUDIO_PRESETS[3].params.clone();
        fast_params.max_iterations = 1;
        fast_params.solver_time_limit_secs = 1.0;

        let (run1, _rx1) = controller.start_run(Arc::clone(&instance.parsed), fast_params.clone());
        let first_cancel = controller
            .active_cancel
            .clone()
            .expect("active cancel flag set");
        assert!(!first_cancel.load(Ordering::Relaxed));

        // Starting run 2 immediately flips run 1's cancellation flag and rejects run 1 snapshots.
        let (run2, _rx2) = controller.start_run(Arc::clone(&instance.parsed), fast_params);
        assert!(run2 > run1);
        assert!(first_cancel.load(Ordering::Relaxed));

        let stale = dummy_snapshot(run1, 1, 150_000);
        let fresh = dummy_snapshot(run2, 1, 150_000);
        assert!(!controller.accept_snapshot(&stale));
        assert!(controller.accept_snapshot(&fresh));
        assert!(!controller.accept_run_id(run1));
        assert!(controller.accept_run_id(run2));

        controller.cancel_active();
        assert!(controller
            .active_cancel
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::Relaxed)));
    }

    #[test]
    fn benchmark_explorer_data_loads_24_grid_rows_and_12_matched_settings() {
        let root = resolve_workspace_root();
        let data = BenchmarkExplorerData::load_from_workspace(&root)
            .expect("load benchmark explorer data");
        assert_eq!(data.report.rows.len(), 24);
        assert_eq!(data.rows.len(), 12);
    }
}
