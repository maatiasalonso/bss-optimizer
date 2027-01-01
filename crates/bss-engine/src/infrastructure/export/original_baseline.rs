use super::benchmark_report::{io_error, replace_between, BenchmarkReportError, PaperGridReport};
use crate::application::use_cases::paper_grid::PAPER_GRID_NEIGHBORHOOD_STRUCTURE;
use crate::application::use_cases::{PaperGridCellRule, PaperGridRow};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use std::path::Path;

pub const ORIGINAL_BASELINE_SCHEMA: &str = "original-baseline/v1";
pub const BASELINE_START_MARKER: &str = "<!-- original-baseline:start -->";
pub const BASELINE_END_MARKER: &str = "<!-- original-baseline:end -->";
/// The original ran with one thread and with eight; the grid of this repository uses every core, so the eight-thread
/// runs are the ones set beside it.
const COMPARED_THREAD_COUNT: usize = 8;
const MILLISECONDS_PER_SECOND: u64 = 1000;
const BALANCE_MATCH_TOLERANCE: f64 = 1e-9;
const UNAVAILABLE_CELL: &str = "-";

/// One run of the original 2020 implementation, read from its result files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OriginalBaselineRow {
    pub instance_file: String,
    pub stations: usize,
    pub balance_alpha: f64,
    pub priority_beta: i32,
    /// Absent where the result folder names no thread count.
    pub threads: Option<usize>,
    pub max_iterations: usize,
    pub neighborhood_steps: Vec<usize>,
    pub neighborhood_size: usize,
    pub initial_objective_m: Option<u32>,
    /// Absent where the result file records 0.
    pub best_objective_m: Option<u32>,
    pub improvements: Option<usize>,
    pub iterations_completed: Option<usize>,
    pub runtime_seconds: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OriginalBaseline {
    pub schema: String,
    pub source: String,
    pub notes: Vec<String>,
    pub rows: Vec<OriginalBaselineRow>,
}

/// One matched setting row comparing the original 2020 baseline against the neighbour-cell and free grid runs.
#[derive(Debug, Clone, PartialEq)]
pub struct BaselineComparisonRow {
    pub instance_file: String,
    pub stations: usize,
    pub balance_alpha: f64,
    pub priority_beta: i32,
    pub original_best_m: Option<u32>,
    pub original_runtime_s: Option<f64>,
    pub neighbour_cells_best_m: Option<u32>,
    pub neighbour_cells_runtime_ms: Option<u64>,
    pub neighbour_cells_feasible: Option<bool>,
    pub free_best_m: Option<u32>,
    pub free_runtime_ms: Option<u64>,
    pub free_feasible: Option<bool>,
}

/// # Errors
/// When the file cannot be read, is not JSON of this shape or carries another schema.
pub fn read_original_baseline(path: &Path) -> Result<OriginalBaseline, BenchmarkReportError> {
    let text = std::fs::read_to_string(path).map_err(|error| io_error(path, &error))?;
    let not_a_baseline = |reason: String| BenchmarkReportError::NotABaseline {
        path: path.to_path_buf(),
        reason,
    };
    let baseline: OriginalBaseline =
        serde_json::from_str(&text).map_err(|error| not_a_baseline(error.to_string()))?;
    if baseline.schema != ORIGINAL_BASELINE_SCHEMA {
        return Err(not_a_baseline(format!(
            "schema is \"{}\", expected \"{ORIGINAL_BASELINE_SCHEMA}\"",
            baseline.schema
        )));
    }
    Ok(baseline)
}

/// The run of the original with the search settings of the row: same instance, alpha and beta, the same iteration
/// limit, steps and neighbours per step, on eight threads.
fn find_matching_run<'a>(
    baseline: &'a OriginalBaseline,
    row: &PaperGridRow,
) -> Option<&'a OriginalBaselineRow> {
    baseline.rows.iter().find(|run| {
        run.instance_file == row.instance_file
            && (run.balance_alpha - row.balance_alpha).abs() < BALANCE_MATCH_TOLERANCE
            && run.priority_beta == row.priority_beta
            && run.threads == Some(COMPARED_THREAD_COUNT)
            && run.max_iterations == row.iterations_requested
            && run.neighborhood_size == row.neighborhood_size
            && run.neighborhood_steps == PAPER_GRID_NEIGHBORHOOD_STRUCTURE
    })
}

fn format_cell<T: std::fmt::Display>(value: Option<T>) -> String {
    value.map_or_else(|| UNAVAILABLE_CELL.to_string(), |value| value.to_string())
}

fn whole_seconds_of(runtime_ms: Option<u64>) -> Option<u64> {
    runtime_ms
        .map(|milliseconds| (milliseconds + MILLISECONDS_PER_SECOND / 2) / MILLISECONDS_PER_SECOND)
}

fn is_same_setting(left: &PaperGridRow, right: &PaperGridRow) -> bool {
    left.instance_file == right.instance_file
        && (left.balance_alpha - right.balance_alpha).abs() < BALANCE_MATCH_TOLERANCE
        && left.priority_beta == right.priority_beta
}

fn describe_steps() -> String {
    PAPER_GRID_NEIGHBORHOOD_STRUCTURE
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Pairs each free grid setting with its neighbour-cell counterpart and matching 8-thread original run.
#[must_use]
pub fn match_baseline_settings(
    report: &PaperGridReport,
    baseline: &OriginalBaseline,
) -> Vec<BaselineComparisonRow> {
    report
        .rows
        .iter()
        .filter(|row| row.cell_rule == PaperGridCellRule::Free)
        .map(|free_row| {
            let cell_row = report.rows.iter().find(|row| {
                row.cell_rule == PaperGridCellRule::NeighbourCells && is_same_setting(row, free_row)
            });
            let original_run = find_matching_run(baseline, free_row);
            BaselineComparisonRow {
                instance_file: free_row.instance_file.clone(),
                stations: free_row.stations,
                balance_alpha: free_row.balance_alpha,
                priority_beta: free_row.priority_beta,
                original_best_m: original_run.and_then(|run| run.best_objective_m),
                original_runtime_s: original_run.map(|run| run.runtime_seconds),
                neighbour_cells_best_m: cell_row.and_then(|row| row.best_objective_m),
                neighbour_cells_runtime_ms: cell_row.and_then(|row| row.runtime_ms),
                neighbour_cells_feasible: cell_row.and_then(|row| row.is_feasible),
                free_best_m: free_row.best_objective_m,
                free_runtime_ms: free_row.runtime_ms,
                free_feasible: free_row.is_feasible,
            }
        })
        .collect()
}

/// One line per setting of the grid: the matching run of the original beside the neighbour-cell row and the free row.
#[must_use]
pub fn render_baseline_comparison(report: &PaperGridReport, baseline: &OriginalBaseline) -> String {
    let parameters = report.rows.first().unwrap_or(&report.quick_row);
    let mut text = String::new();
    let _ = writeln!(
        text,
        "Original: one run per setting of the 2020 implementation (rVNS in Julia, assignment models solved by Gurobi with its default parameters), with {COMPARED_THREAD_COUNT} threads, at most {} iterations, steps {} and {} neighbours per step. The stored file holds {} runs of it. This repository: the rows of the table above. The machines, the solvers and the stop rule of an assignment model differ, so the numbers stand side by side and no ratio is derived from them.",
        parameters.iterations_requested,
        describe_steps(),
        parameters.neighborhood_size,
        baseline.rows.len(),
    );
    text.push('\n');
    text.push_str("| Instance | Stations | alpha | beta | Original best (m) | Original runtime (s) | Neighbour cells best (m) | Neighbour cells runtime (s) | Free best (m) | Free runtime (s) |\n");
    text.push_str("|---|---|---|---|---|---|---|---|---|---|\n");
    for row in match_baseline_settings(report, baseline) {
        let _ = writeln!(
            text,
            "| {} | {} | {:.1} | {} | {} | {} | {} | {} | {} | {} |",
            row.instance_file,
            row.stations,
            row.balance_alpha,
            row.priority_beta,
            format_cell(row.original_best_m),
            format_cell(
                row.original_runtime_s
                    .map(|seconds| format!("{seconds:.0}"))
            ),
            format_cell(row.neighbour_cells_best_m),
            format_cell(whole_seconds_of(row.neighbour_cells_runtime_ms)),
            format_cell(row.free_best_m),
            format_cell(whole_seconds_of(row.free_runtime_ms)),
        );
    }
    text.truncate(text.trim_end().len());
    text
}

/// The README with the comparison between the baseline markers replaced; nothing when it has neither marker.
///
/// # Errors
/// When the README holds only one of the two markers, or holds them out of order.
pub fn replace_baseline_block(
    readme_text: &str,
    rendered_comparison: &str,
    readme_path: &Path,
) -> Result<Option<String>, BenchmarkReportError> {
    let has_start = readme_text.contains(BASELINE_START_MARKER);
    let has_end = readme_text.contains(BASELINE_END_MARKER);
    if !has_start && !has_end {
        return Ok(None);
    }
    replace_between(
        readme_text,
        rendered_comparison,
        BASELINE_START_MARKER,
        BASELINE_END_MARKER,
    )
    .map(Some)
    .ok_or_else(|| BenchmarkReportError::ReadmeHalfBaselineBlock {
        path: readme_path.to_path_buf(),
    })
}

/// # Errors
/// When the README cannot be read or holds half a baseline block.
pub fn has_baseline_block(readme_path: &Path) -> Result<bool, BenchmarkReportError> {
    let text =
        std::fs::read_to_string(readme_path).map_err(|error| io_error(readme_path, &error))?;
    Ok(replace_baseline_block(&text, "", readme_path)?.is_some())
}

/// Rewrites the comparison in the README; true when the README has the block.
///
/// # Errors
/// When the README cannot be read or written, or holds half a baseline block.
pub fn update_readme_baseline_block(
    readme_path: &Path,
    rendered_comparison: &str,
) -> Result<bool, BenchmarkReportError> {
    let current =
        std::fs::read_to_string(readme_path).map_err(|error| io_error(readme_path, &error))?;
    let Some(updated) = replace_baseline_block(&current, rendered_comparison, readme_path)? else {
        return Ok(false);
    };
    if updated != current {
        std::fs::write(readme_path, updated).map_err(|error| io_error(readme_path, &error))?;
    }
    Ok(true)
}
