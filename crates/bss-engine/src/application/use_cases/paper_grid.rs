use super::optimize::{
    OptimizationConfig, OptimizationOutput, OptimizeDistrictingUseCase, OptimizeError,
};
use crate::application::ports::{AssignmentSolverPort, CellLayoutPort, SpatialClustererPort};
use bss_domain::{
    find_constraint_violations, CellNeighborhood, ConstraintCheckInput, DistanceMatrix,
    DistrictingSolution, Meters, PriorityTier, ReachabilityMap, Station,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const PAPER_GRID_SEED: u64 = 42;
pub const PAPER_GRID_ITERATIONS: usize = 300;
/// The paper stops a search after a quarter of its iterations pass without improvement.
pub const PAPER_GRID_STALE_ITERATION_LIMIT: usize = PAPER_GRID_ITERATIONS / 4;
pub const PAPER_GRID_NEIGHBORHOOD_SIZE: usize = 3;
pub const PAPER_GRID_NEIGHBORHOOD_STRUCTURE: [usize; 3] = [1, 2, 3];
pub const PAPER_GRID_SOLVER_TIME_LIMIT_SECONDS: f64 = 10_000.0;
/// The paper stops an assignment model at a 2 % gap between incumbent and bound.
pub const PAPER_GRID_SOLVER_MIP_GAP: f64 = 0.02;
pub const PAPER_GRID_WALL_CLOCK_CAP_SECONDS: u64 = 14_400;
pub const PAPER_GRID_INSTANCE_PATHS: [&str; 3] =
    ["data/PT_V1.dat", "data/PT_V2.dat", "data/Ins_PT_452_15.dat"];
pub const PAPER_GRID_BALANCE_VALUES: [f64; 2] = [0.2, 0.5];
pub const PAPER_GRID_PRIORITY_VALUES: [i32; 2] = [5, 10];

pub const QUICK_CELL_INSTANCE_PATH: &str = "data/PT_V1.dat";
pub const QUICK_CELL_BALANCE: f64 = 0.5;
pub const QUICK_CELL_PRIORITY: i32 = 10;
pub const QUICK_CELL_ITERATIONS: usize = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaperGridStatus {
    Solved,
    NoFeasibleStart,
    NotRunWallClockCap,
}

/// Which hubs a station may go to, and which stations a hub may be swapped with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaperGridCellRule {
    /// Any hub within reach; a hub swap stays inside its clustering group.
    #[default]
    Free,
    /// The rule of the paper: the own grid cell or a cell beside it, for assignments and for hub swaps.
    NeighbourCells,
}

/// One measured cell of the grid: an instance at one (alpha, beta) setting under one cell rule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaperGridRow {
    pub instance_file: String,
    pub stations: usize,
    pub num_clusters: usize,
    pub dmax_m: u32,
    pub balance_alpha: f64,
    pub priority_beta: i32,
    pub seed: u64,
    pub iterations_requested: usize,
    pub neighborhood_size: usize,
    pub solver_time_limit_seconds: f64,
    pub status: PaperGridStatus,
    /// True when the cell produced no solution: no feasible start, or never started.
    pub no_solution_within_cap: bool,
    pub is_feasible: Option<bool>,
    pub violation_count: Option<usize>,
    pub largest_balance_ratio: Option<f64>,
    pub tier1_min_per_district: Option<usize>,
    pub tier1_max_per_district: Option<usize>,
    pub initial_objective_m: Option<u32>,
    pub best_objective_m: Option<u32>,
    pub num_improvements: Option<usize>,
    pub runtime_ms: Option<u64>,
    /// Assignment models that stopped at the solver time limit; absent in reports written before it was counted.
    #[serde(default)]
    pub time_limited_solves: Option<usize>,
    /// Relative gap at which an assignment model stopped; absent in reports written before it was set.
    #[serde(default)]
    pub solver_mip_gap: Option<f64>,
    /// Consecutive iterations without improvement after which the cell stops; absent when it runs them all.
    #[serde(default)]
    pub stale_iteration_limit: Option<usize>,
    /// Iterations the cell ran before it stopped; absent in reports written before it was counted.
    #[serde(default)]
    pub iterations_run: Option<usize>,
    /// Reports written before the neighbour-cell rule existed hold free rows only.
    #[serde(default)]
    pub cell_rule: PaperGridCellRule,
    /// Name of the clustering or of the grid the row started from; absent in reports written before it was stored.
    #[serde(default)]
    pub partition: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PaperGridResults {
    pub rows: Vec<PaperGridRow>,
    pub quick_row: PaperGridRow,
}

/// When `HiGHS` stops one assignment model: at the relative gap or at the time limit, whichever comes first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaperGridSolverLimits {
    pub time_limit_seconds: f64,
    pub mip_gap: f64,
}

impl PaperGridSolverLimits {
    /// The limits the paper states: a 2 % gap or 10,000 s.
    pub const PAPER: Self = Self {
        time_limit_seconds: PAPER_GRID_SOLVER_TIME_LIMIT_SECONDS,
        mip_gap: PAPER_GRID_SOLVER_MIP_GAP,
    };
}

#[derive(Debug, Clone)]
pub struct PaperGridConfig {
    /// Empty means no grid rows, only the quick cell.
    pub instance_paths: Vec<PathBuf>,
    pub balance_values: Vec<f64>,
    pub priority_values: Vec<i32>,
    pub iterations: usize,
    /// Consecutive iterations without improvement after which a cell stops; `None` runs them all.
    pub max_stale_iterations: Option<usize>,
    pub solver_limits: PaperGridSolverLimits,
    pub wall_clock_cap: Duration,
    pub quick_instance_path: PathBuf,
}

impl PaperGridConfig {
    pub fn paper_profile(solver_limits: PaperGridSolverLimits, wall_clock_cap: Duration) -> Self {
        Self {
            instance_paths: PAPER_GRID_INSTANCE_PATHS
                .iter()
                .map(PathBuf::from)
                .collect(),
            balance_values: PAPER_GRID_BALANCE_VALUES.to_vec(),
            priority_values: PAPER_GRID_PRIORITY_VALUES.to_vec(),
            iterations: PAPER_GRID_ITERATIONS,
            max_stale_iterations: Some(PAPER_GRID_STALE_ITERATION_LIMIT),
            solver_limits,
            wall_clock_cap,
            quick_instance_path: PathBuf::from(QUICK_CELL_INSTANCE_PATH),
        }
    }

    #[must_use]
    pub fn quick_profile(solver_limits: PaperGridSolverLimits) -> Self {
        Self {
            instance_paths: Vec::new(),
            ..Self::paper_profile(solver_limits, Duration::MAX)
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaperGridError {
    InstanceUnavailable {
        instance_file: String,
        reason: String,
    },
    CellLayoutUnavailable {
        instance_file: String,
        reason: String,
    },
}

impl std::fmt::Display for PaperGridError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InstanceUnavailable {
                instance_file,
                reason,
            } => write!(
                f,
                "paper-grid cannot load instance {instance_file}: {reason}"
            ),
            Self::CellLayoutUnavailable {
                instance_file,
                reason,
            } => write!(
                f,
                "paper-grid cannot lay grid cells over instance {instance_file}: {reason}"
            ),
        }
    }
}

impl std::error::Error for PaperGridError {}

/// Everything a cell needs from one loaded instance, borrowed from the adapter.
pub struct PaperGridInstanceView<'a> {
    pub stations: &'a [Station],
    pub distances: &'a DistanceMatrix,
    pub reachability: &'a ReachabilityMap,
    pub dmax: Meters,
    pub num_clusters: usize,
    pub default_allprior: bool,
    pub solver: &'a dyn AssignmentSolverPort,
    /// Set under the neighbour-cell rule; `reachability` and `solver` are then already limited to those cells.
    pub cell_neighborhood: Option<&'a CellNeighborhood>,
}

/// Loads an instance and builds its solver, so the use case stays free of file and solver crates.
pub trait PaperGridEnvironmentPort: std::fmt::Debug {
    /// With a cell layout the view carries its cells, and a reachability and a solver limited to neighbouring cells.
    fn with_instance(
        &self,
        instance_path: &Path,
        solver_limits: PaperGridSolverLimits,
        cell_layout: Option<&dyn CellLayoutPort>,
        visit: &mut dyn FnMut(&PaperGridInstanceView<'_>),
    ) -> Result<(), PaperGridError>;
}

pub struct PaperGridUseCase<'a> {
    environment: &'a dyn PaperGridEnvironmentPort,
    clusterer: &'a dyn SpatialClustererPort,
    config: PaperGridConfig,
    cell_layout: Option<&'a dyn CellLayoutPort>,
}

impl std::fmt::Debug for PaperGridInstanceView<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PaperGridInstanceView")
            .field("stations_count", &self.stations.len())
            .field("num_clusters", &self.num_clusters)
            .field("dmax", &self.dmax)
            .field("has_cell_neighborhood", &self.cell_neighborhood.is_some())
            .finish()
    }
}

impl std::fmt::Debug for PaperGridUseCase<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PaperGridUseCase")
            .field("config", &self.config)
            .field("has_cell_layout", &self.cell_layout.is_some())
            .finish()
    }
}

#[derive(Debug, Clone, Copy)]
struct CellSetting {
    balance: f64,
    priority: i32,
    iterations: usize,
    max_stale_iterations: Option<usize>,
}

impl<'a> PaperGridUseCase<'a> {
    pub fn new(
        environment: &'a dyn PaperGridEnvironmentPort,
        clusterer: &'a dyn SpatialClustererPort,
        config: PaperGridConfig,
    ) -> Self {
        Self {
            environment,
            clusterer,
            config,
            cell_layout: None,
        }
    }

    /// With a layout, every grid cell is also measured under the neighbour-cell rule of the paper, on that grid.
    #[must_use]
    pub fn with_cell_layout(mut self, cell_layout: Option<&'a dyn CellLayoutPort>) -> Self {
        self.cell_layout = cell_layout;
        self
    }

    pub fn execute(&self) -> Result<PaperGridResults, PaperGridError> {
        self.execute_with_progress(&mut |_| {})
    }

    /// Same as `execute`, and hands over each grid row when its cell ends, so a run of hours can be followed.
    pub fn execute_with_progress(
        &self,
        on_row: &mut dyn FnMut(&PaperGridRow),
    ) -> Result<PaperGridResults, PaperGridError> {
        let grid_started_at = Instant::now();
        let mut rows = Vec::new();

        for instance_path in &self.config.instance_paths {
            let settings = self.grid_settings();
            let mut rows_by_rule: Vec<Vec<PaperGridRow>> = Vec::new();
            for cell_rule in self.cell_rules() {
                let mut rule_rows = Vec::with_capacity(settings.len());
                self.environment.with_instance(
                    instance_path,
                    self.config.solver_limits,
                    self.layout_for(cell_rule),
                    &mut |view| {
                        for setting in &settings {
                            let is_cap_passed =
                                grid_started_at.elapsed() >= self.config.wall_clock_cap;
                            let row = self.measure_cell(
                                view,
                                instance_path,
                                *setting,
                                cell_rule,
                                is_cap_passed,
                            );
                            on_row(&row);
                            rule_rows.push(row);
                        }
                    },
                )?;
                rows_by_rule.push(rule_rows);
            }
            // One setting after another, each rule beside the other, so the two modes read as pairs.
            for setting_position in 0..settings.len() {
                for rule_rows in &rows_by_rule {
                    if let Some(row) = rule_rows.get(setting_position) {
                        rows.push(row.clone());
                    }
                }
            }
        }

        // The quick cell always runs: the stored file carries its row for the test comparison.
        let mut quick_rows = Vec::new();
        let quick_setting = CellSetting {
            balance: QUICK_CELL_BALANCE,
            priority: QUICK_CELL_PRIORITY,
            iterations: QUICK_CELL_ITERATIONS,
            max_stale_iterations: None,
        };
        self.environment.with_instance(
            &self.config.quick_instance_path,
            self.config.solver_limits,
            None,
            &mut |view| {
                quick_rows.push(self.measure_cell(
                    view,
                    &self.config.quick_instance_path,
                    quick_setting,
                    PaperGridCellRule::Free,
                    false,
                ));
            },
        )?;
        let quick_row = quick_rows
            .pop()
            .ok_or_else(|| PaperGridError::InstanceUnavailable {
                instance_file: self.config.quick_instance_path.display().to_string(),
                reason: "environment never visited the quick instance".to_string(),
            })?;

        Ok(PaperGridResults { rows, quick_row })
    }

    /// Free allocation always; the neighbour-cell rule only when a grid was given to lay over the instances.
    fn cell_rules(&self) -> Vec<PaperGridCellRule> {
        let mut cell_rules = vec![PaperGridCellRule::Free];
        if self.cell_layout.is_some() {
            cell_rules.push(PaperGridCellRule::NeighbourCells);
        }
        cell_rules
    }

    fn layout_for(&self, cell_rule: PaperGridCellRule) -> Option<&'a dyn CellLayoutPort> {
        match cell_rule {
            PaperGridCellRule::Free => None,
            PaperGridCellRule::NeighbourCells => self.cell_layout,
        }
    }

    fn partition_name(&self, cell_rule: PaperGridCellRule) -> &'static str {
        self.layout_for(cell_rule).map_or_else(
            || self.clusterer.algorithm_name(),
            CellLayoutPort::layout_name,
        )
    }

    fn grid_settings(&self) -> Vec<CellSetting> {
        let mut settings = Vec::new();
        for &balance in &self.config.balance_values {
            for &priority in &self.config.priority_values {
                settings.push(CellSetting {
                    balance,
                    priority,
                    iterations: self.config.iterations,
                    max_stale_iterations: self.config.max_stale_iterations,
                });
            }
        }
        settings
    }

    fn measure_cell(
        &self,
        view: &PaperGridInstanceView<'_>,
        instance_path: &Path,
        setting: CellSetting,
        cell_rule: PaperGridCellRule,
        is_cap_passed: bool,
    ) -> PaperGridRow {
        let mut row = self.empty_row(view, instance_path, setting, cell_rule);
        if is_cap_passed {
            row.status = PaperGridStatus::NotRunWallClockCap;
            row.no_solution_within_cap = true;
            return row;
        }

        match self.run_optimizer(view, setting) {
            Ok(output) => Self::fill_solved_row(&mut row, view, setting, &output),
            Err(OptimizeError::NoFeasibleInitialSolution { .. }) => {
                row.status = PaperGridStatus::NoFeasibleStart;
                row.no_solution_within_cap = true;
            }
            Err(OptimizeError::Cancelled) => {
                row.status = PaperGridStatus::NotRunWallClockCap;
                row.no_solution_within_cap = true;
            }
        }
        row
    }

    fn run_optimizer(
        &self,
        view: &PaperGridInstanceView<'_>,
        setting: CellSetting,
    ) -> Result<OptimizationOutput, OptimizeError> {
        // Under the neighbour-cell rule the grid cells are the groups; otherwise the clustering makes them.
        let partitions = view.cell_neighborhood.map_or_else(
            || {
                self.clusterer
                    .partition(view.stations, view.num_clusters, PAPER_GRID_SEED)
            },
            |cells| cells.cells().to_vec(),
        );
        OptimizeDistrictingUseCase::new(
            view.stations,
            view.distances,
            view.reachability,
            view.dmax,
            &partitions,
            view.solver,
            OptimizationConfig {
                max_iterations: setting.iterations,
                max_stale_iterations: setting.max_stale_iterations,
                neighborhood_structure: PAPER_GRID_NEIGHBORHOOD_STRUCTURE.to_vec(),
                neighborhood_size: PAPER_GRID_NEIGHBORHOOD_SIZE,
                balance: setting.balance,
                priority: setting.priority,
                allprior: view.default_allprior,
                seed: PAPER_GRID_SEED,
            },
        )
        .with_cell_neighborhood(view.cell_neighborhood)
        .execute(|_, _, _, _| {})
    }

    fn empty_row(
        &self,
        view: &PaperGridInstanceView<'_>,
        instance_path: &Path,
        setting: CellSetting,
        cell_rule: PaperGridCellRule,
    ) -> PaperGridRow {
        PaperGridRow {
            instance_file: instance_path.display().to_string(),
            stations: view.stations.len(),
            num_clusters: view.num_clusters,
            dmax_m: view.dmax.0,
            balance_alpha: setting.balance,
            priority_beta: setting.priority,
            seed: PAPER_GRID_SEED,
            iterations_requested: setting.iterations,
            neighborhood_size: PAPER_GRID_NEIGHBORHOOD_SIZE,
            solver_time_limit_seconds: self.config.solver_limits.time_limit_seconds,
            status: PaperGridStatus::Solved,
            no_solution_within_cap: false,
            is_feasible: None,
            violation_count: None,
            largest_balance_ratio: None,
            tier1_min_per_district: None,
            tier1_max_per_district: None,
            initial_objective_m: None,
            best_objective_m: None,
            num_improvements: None,
            runtime_ms: None,
            time_limited_solves: None,
            solver_mip_gap: Some(self.config.solver_limits.mip_gap),
            stale_iteration_limit: setting.max_stale_iterations,
            iterations_run: None,
            cell_rule,
            partition: Some(self.partition_name(cell_rule).to_string()),
        }
    }

    /// The checker, not the solver, decides feasibility: it is re-run on the returned assignment.
    fn fill_solved_row(
        row: &mut PaperGridRow,
        view: &PaperGridInstanceView<'_>,
        setting: CellSetting,
        output: &OptimizationOutput,
    ) {
        let violations = find_constraint_violations(&ConstraintCheckInput {
            solution: &output.solution,
            stations: view.stations,
            reachability: view.reachability,
            balance_ratio: setting.balance,
            priority_tolerance: setting.priority,
            num_clusters: view.num_clusters,
            all_priorities: view.default_allprior,
            cell_neighborhood: view.cell_neighborhood,
        });
        let tier1_counts = tier1_counts_per_district(&output.solution);
        row.is_feasible = Some(violations.is_empty());
        row.violation_count = Some(violations.len());
        row.largest_balance_ratio = Some(largest_balance_ratio(&output.solution, view.stations));
        row.tier1_min_per_district = tier1_counts.iter().copied().min();
        row.tier1_max_per_district = tier1_counts.iter().copied().max();
        row.initial_objective_m = Some(output.initial_objective.0);
        row.best_objective_m = Some(output.solution.total_distance.0);
        row.num_improvements = Some(output.num_improvements);
        row.runtime_ms = Some(output.runtime_ms);
        row.time_limited_solves = Some(output.time_limited_solves);
        row.iterations_run = Some(output.iterations.len());
    }
}

fn tier1_counts_per_district(solution: &DistrictingSolution) -> Vec<usize> {
    solution
        .districts
        .iter()
        .map(|district| district.priority_distribution[PriorityTier::Tier1.as_index()])
        .collect()
}

// Reason: numeric conversion at a bounded boundary (station counts, distances, SQLite integers) stays far below the lossy range.
#[allow(clippy::cast_precision_loss)]
fn largest_balance_ratio(solution: &DistrictingSolution, stations: &[Station]) -> f64 {
    solution
        .districts
        .iter()
        .map(|district| {
            let (sum_plus, sum_minus) = district
                .member_stations
                .iter()
                .map(|&member| &stations[member.0])
                .fold((0i64, 0i64), |(plus, minus), station| {
                    (
                        plus + i64::from(station.r_plus),
                        minus + i64::from(station.r_minus),
                    )
                });
            let activity = sum_plus + sum_minus;
            if activity == 0 {
                0.0
            } else {
                (sum_plus - sum_minus).abs() as f64 / activity as f64
            }
        })
        .fold(0.0, f64::max)
}
