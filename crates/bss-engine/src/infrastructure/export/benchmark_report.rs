use super::original_baseline::{BASELINE_END_MARKER, BASELINE_START_MARKER};
use crate::application::ports::{AssignmentSolverPort, CellLayoutPort};
use crate::application::use_cases::paper_grid::{
    PaperGridCellRule, PaperGridEnvironmentPort, PaperGridError, PaperGridInstanceView,
    PaperGridResults, PaperGridRow, PaperGridSolverLimits, PaperGridStatus,
};
use crate::infrastructure::data_loader::load_instance_from_files;
use crate::infrastructure::solver::HighsAssignmentSolver;
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

pub const PAPER_GRID_SCHEMA: &str = "paper-grid/v1";
pub const PAPER_GRID_SOLVER_NAME: &str = "HiGHS via good_lp";
pub const README_START_MARKER: &str = "<!-- paper-grid:start -->";
pub const README_END_MARKER: &str = "<!-- paper-grid:end -->";
const SCHEMA_FIELD: &str = "schema";
const UNAVAILABLE_CELL: &str = "-";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MachineDescription {
    pub os: String,
    pub cpu_architecture: String,
    pub cpu_model: Option<String>,
    pub core_count: usize,
}

impl MachineDescription {
    pub fn detect() -> Self {
        Self {
            os: std::env::consts::OS.to_string(),
            cpu_architecture: std::env::consts::ARCH.to_string(),
            cpu_model: detect_cpu_model(),
            core_count: std::thread::available_parallelism().map_or(1, usize::from),
        }
    }

    #[must_use]
    pub fn is_same_platform_as(&self, other: &Self) -> bool {
        self.os == other.os && self.cpu_architecture == other.cpu_architecture
    }
}

fn detect_cpu_model() -> Option<String> {
    if cfg!(target_os = "macos") {
        let output = std::process::Command::new("sysctl")
            .args(["-n", "machdep.cpu.brand_string"])
            .output()
            .ok()?;
        let model = String::from_utf8(output.stdout).ok()?.trim().to_string();
        return (!model.is_empty()).then_some(model);
    }
    let cpuinfo = std::fs::read_to_string("/proc/cpuinfo").ok()?;
    cpuinfo
        .lines()
        .find_map(|line| line.strip_prefix("model name"))
        .and_then(|rest| rest.split_once(':'))
        .map(|(_, model)| model.trim().to_string())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PaperGridReport {
    pub schema: String,
    pub recorded_on: String,
    pub crate_version: String,
    pub solver: String,
    pub machine: MachineDescription,
    pub wall_clock_cap_seconds: u64,
    pub rows: Vec<PaperGridRow>,
    pub quick_row: PaperGridRow,
}

impl PaperGridReport {
    #[must_use]
    pub fn from_results(results: PaperGridResults, wall_clock_cap_seconds: u64) -> Self {
        Self {
            schema: PAPER_GRID_SCHEMA.to_string(),
            recorded_on: chrono::Utc::now().format("%Y-%m-%d").to_string(),
            crate_version: env!("CARGO_PKG_VERSION").to_string(),
            solver: PAPER_GRID_SOLVER_NAME.to_string(),
            machine: MachineDescription::detect(),
            wall_clock_cap_seconds,
            rows: results.rows,
            quick_row: results.quick_row,
        }
    }
}

#[derive(Debug)]
pub enum BenchmarkReportError {
    ForeignFile { path: PathBuf },
    NotAReport { path: PathBuf, reason: String },
    OutputDirectoryMissing { path: PathBuf },
    ReadmeMissingMarkers { path: PathBuf },
    NotABaseline { path: PathBuf, reason: String },
    ReadmeHalfBaselineBlock { path: PathBuf },
    Io { path: PathBuf, reason: String },
}

impl std::fmt::Display for BenchmarkReportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ForeignFile { path } => write!(
                f,
                "refusing to overwrite {}: the file exists and is not a paper-grid report (no \"{SCHEMA_FIELD}\": \"{PAPER_GRID_SCHEMA}\" field); choose another --out",
                path.display()
            ),
            Self::NotAReport { path, reason } => write!(
                f,
                "{} is not a readable paper-grid report: {reason}",
                path.display()
            ),
            Self::OutputDirectoryMissing { path } => write!(
                f,
                "the directory for {} does not exist and paper-grid creates no directories; create it first",
                path.display()
            ),
            Self::ReadmeMissingMarkers { path } => write!(
                f,
                "refusing to edit {}: it must contain {README_START_MARKER} followed by {README_END_MARKER}",
                path.display()
            ),
            Self::NotABaseline { path, reason } => write!(
                f,
                "{} is not a readable baseline of the original implementation: {reason}",
                path.display()
            ),
            Self::ReadmeHalfBaselineBlock { path } => write!(
                f,
                "refusing to edit {}: it holds only one of {BASELINE_START_MARKER} and {BASELINE_END_MARKER}, or holds them out of order",
                path.display()
            ),
            Self::Io { path, reason } => {
                write!(f, "paper-grid I/O failure on {}: {reason}", path.display())
            }
        }
    }
}

impl std::error::Error for BenchmarkReportError {}

pub(super) fn io_error(path: &Path, error: &std::io::Error) -> BenchmarkReportError {
    BenchmarkReportError::Io {
        path: path.to_path_buf(),
        reason: error.to_string(),
    }
}

/// Run before the grid starts so a refused path never costs a full grid run.
pub fn ensure_out_path_is_writable(path: &Path) -> Result<(), BenchmarkReportError> {
    if path.exists() {
        let existing = std::fs::read_to_string(path).map_err(|error| io_error(path, &error))?;
        let is_own_report = serde_json::from_str::<serde_json::Value>(&existing)
            .ok()
            .and_then(|value| {
                value
                    .get(SCHEMA_FIELD)
                    .and_then(|v| v.as_str())
                    .map(str::to_owned)
            })
            .is_some_and(|schema| schema == PAPER_GRID_SCHEMA);
        return if is_own_report {
            Ok(())
        } else {
            Err(BenchmarkReportError::ForeignFile {
                path: path.to_path_buf(),
            })
        };
    }
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    match parent {
        Some(directory) if !directory.is_dir() => {
            Err(BenchmarkReportError::OutputDirectoryMissing {
                path: path.to_path_buf(),
            })
        }
        _ => Ok(()),
    }
}

pub fn write_paper_grid_report(
    report: &PaperGridReport,
    path: &Path,
) -> Result<(), BenchmarkReportError> {
    ensure_out_path_is_writable(path)?;
    let mut text =
        serde_json::to_string_pretty(report).map_err(|error| BenchmarkReportError::NotAReport {
            path: path.to_path_buf(),
            reason: error.to_string(),
        })?;
    text.push('\n');
    std::fs::write(path, text).map_err(|error| io_error(path, &error))
}

pub fn read_paper_grid_report(path: &Path) -> Result<PaperGridReport, BenchmarkReportError> {
    let text = std::fs::read_to_string(path).map_err(|error| io_error(path, &error))?;
    let report: PaperGridReport =
        serde_json::from_str(&text).map_err(|error| BenchmarkReportError::NotAReport {
            path: path.to_path_buf(),
            reason: error.to_string(),
        })?;
    if report.schema == PAPER_GRID_SCHEMA {
        Ok(report)
    } else {
        Err(BenchmarkReportError::NotAReport {
            path: path.to_path_buf(),
            reason: format!("schema {} is not {PAPER_GRID_SCHEMA}", report.schema),
        })
    }
}

fn format_optional<T: std::fmt::Display>(value: Option<T>) -> String {
    value.map_or_else(|| UNAVAILABLE_CELL.to_string(), |inner| inner.to_string())
}

fn describe_status(row: &PaperGridRow) -> &'static str {
    match row.status {
        PaperGridStatus::Solved => "solved",
        PaperGridStatus::NoFeasibleStart => "no feasible start",
        PaperGridStatus::NotRunWallClockCap => "not run (wall-clock cap)",
    }
}

fn describe_cell_rule(cell_rule: PaperGridCellRule) -> &'static str {
    match cell_rule {
        PaperGridCellRule::Free => "free",
        PaperGridCellRule::NeighbourCells => "neighbour cells",
    }
}

/// Says which grouping each cell rule started from; empty when the report holds no row of that rule.
fn describe_cell_rules(report: &PaperGridReport) -> String {
    let partition_of = |cell_rule: PaperGridCellRule| {
        report
            .rows
            .iter()
            .find(|row| row.cell_rule == cell_rule)
            .map(|row| row.partition.as_deref().unwrap_or("an unnamed grouping"))
    };
    let mut text = String::new();
    if let Some(grid) = partition_of(PaperGridCellRule::NeighbourCells) {
        let free = partition_of(PaperGridCellRule::Free).unwrap_or("an unnamed grouping");
        let _ = write!(
            text,
            " Each setting is measured under two allocation rules. Free: a station may go to any hub within reach, and the search starts from the groups of {free}. Neighbour cells: the rule of the paper, where a station goes only to a hub in its own grid cell or in a cell beside it and a hub swap stays within those cells, on the grid named {grid}."
        );
    }
    text
}

fn describe_feasibility(row: &PaperGridRow) -> &'static str {
    match row.is_feasible {
        Some(true) => "yes",
        Some(false) => "no",
        None => UNAVAILABLE_CELL,
    }
}

/// Pure function of the report, so two renders of the same file are byte-identical.
#[must_use]
pub fn render_markdown_table(report: &PaperGridReport) -> String {
    let parameters = report.rows.first().unwrap_or(&report.quick_row);
    let cpu = report.machine.cpu_model.as_deref().unwrap_or("unknown CPU");
    let mut text = String::new();
    let _ = writeln!(
        text,
        "Measured {} on {} {} ({cpu}, {} cores) with {} and bss-optimizer {}. Seed {}, at most {} iterations per cell, stopping after {} consecutive iterations without improvement, neighbourhood size {}. An assignment model stops at a relative gap of {} or after {} s. {} s wall-clock cap for the grid, checked before each cell starts, so a cell that starts before the cap runs to its end.{} Hardware differs from the paper's, so no speedup ratio is claimed.",
        report.recorded_on,
        report.machine.os,
        report.machine.cpu_architecture,
        report.machine.core_count,
        report.solver,
        report.crate_version,
        parameters.seed,
        parameters.iterations_requested,
        format_optional(parameters.stale_iteration_limit),
        parameters.neighborhood_size,
        format_optional(parameters.solver_mip_gap),
        parameters.solver_time_limit_seconds,
        report.wall_clock_cap_seconds,
        describe_cell_rules(report),
    );
    text.push('\n');
    text.push_str("| Instance | Stations | K | alpha | beta | Allocation | Status | Feasible | Violations | Initial (m) | Best (m) | Iterations run | Runtime (ms) | Time-limited solves |\n");
    text.push_str("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n");
    for row in &report.rows {
        let _ = writeln!(
            text,
            "| {} | {} | {} | {:.1} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
            row.instance_file,
            row.stations,
            row.num_clusters,
            row.balance_alpha,
            row.priority_beta,
            describe_cell_rule(row.cell_rule),
            describe_status(row),
            describe_feasibility(row),
            format_optional(row.violation_count),
            format_optional(row.initial_objective_m),
            format_optional(row.best_objective_m),
            format_optional(row.iterations_run),
            format_optional(row.runtime_ms),
            format_optional(row.time_limited_solves),
        );
    }
    text.truncate(text.trim_end().len());
    text
}

/// The text with what stands between the two markers replaced, or nothing when a marker is missing or the end marker
/// comes first.
pub(super) fn replace_between(
    readme_text: &str,
    rendered_block: &str,
    start_marker: &str,
    end_marker: &str,
) -> Option<String> {
    let content_from = readme_text.find(start_marker)? + start_marker.len();
    let end_at = content_from + readme_text[content_from..].find(end_marker)?;
    Some(format!(
        "{}\n{rendered_block}\n{}",
        &readme_text[..content_from],
        &readme_text[end_at..]
    ))
}

/// Replaces only the text between the markers; fails rather than touching a README without both.
pub fn replace_between_markers(
    readme_text: &str,
    rendered_table: &str,
    readme_path: &Path,
) -> Result<String, BenchmarkReportError> {
    replace_between(
        readme_text,
        rendered_table,
        README_START_MARKER,
        README_END_MARKER,
    )
    .ok_or_else(|| BenchmarkReportError::ReadmeMissingMarkers {
        path: readme_path.to_path_buf(),
    })
}

pub fn read_readme_with_markers(path: &Path) -> Result<String, BenchmarkReportError> {
    let text = std::fs::read_to_string(path).map_err(|error| io_error(path, &error))?;
    replace_between_markers(&text, "", path)?;
    Ok(text)
}

pub fn update_readme_file(
    readme_path: &Path,
    rendered_table: &str,
) -> Result<(), BenchmarkReportError> {
    let current = read_readme_with_markers(readme_path)?;
    let updated = replace_between_markers(&current, rendered_table, readme_path)?;
    if updated == current {
        return Ok(());
    }
    std::fs::write(readme_path, updated).map_err(|error| io_error(readme_path, &error))
}

/// Production adapter: instance files from disk, assignment models solved by `HiGHS`.
#[derive(Debug, Clone)]
pub struct HighsPaperGridEnvironment {
    geodata_path: PathBuf,
}

impl HighsPaperGridEnvironment {
    #[must_use]
    pub fn new(geodata_path: PathBuf) -> Self {
        Self { geodata_path }
    }
}

impl PaperGridEnvironmentPort for HighsPaperGridEnvironment {
    fn with_instance(
        &self,
        instance_path: &Path,
        solver_limits: PaperGridSolverLimits,
        cell_layout: Option<&dyn CellLayoutPort>,
        visit: &mut dyn FnMut(&PaperGridInstanceView<'_>),
    ) -> Result<(), PaperGridError> {
        let instance =
            load_instance_from_files(instance_path, &self.geodata_path).map_err(|error| {
                PaperGridError::InstanceUnavailable {
                    instance_file: instance_path.display().to_string(),
                    reason: error.to_string(),
                }
            })?;
        let cell_neighborhood = cell_layout
            .map(|layout| layout.cell_neighborhood(&instance.stations, instance.num_clusters))
            .transpose()
            .map_err(|error| PaperGridError::CellLayoutUnavailable {
                instance_file: instance_path.display().to_string(),
                reason: error.to_string(),
            })?;
        // Narrowed once, so the solver, the search and the checker all read the same pairs.
        let restricted_reachability = cell_neighborhood
            .as_ref()
            .map(|cells| instance.reachability.restricted_to_neighbor_cells(cells));
        let reachability = restricted_reachability
            .as_ref()
            .unwrap_or(&instance.reachability);
        let solver = HighsAssignmentSolver::new(
            &instance.stations,
            &instance.distances,
            reachability,
            &instance.priority_buckets,
            instance.dmax,
        )
        .with_time_limit(Some(solver_limits.time_limit_seconds))
        .with_mip_gap(Some(solver_limits.mip_gap));
        let solver_port: &dyn AssignmentSolverPort = &solver;
        visit(&PaperGridInstanceView {
            stations: &instance.stations,
            distances: &instance.distances,
            reachability,
            dmax: instance.dmax,
            num_clusters: instance.num_clusters,
            default_allprior: instance.default_allprior,
            solver: solver_port,
            cell_neighborhood: cell_neighborhood.as_ref(),
        });
        Ok(())
    }
}
