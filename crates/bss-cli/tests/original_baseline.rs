use bss_optimizer::infrastructure::export::{
    read_original_baseline, read_paper_grid_report, render_baseline_comparison,
    replace_baseline_block, OriginalBaseline, BASELINE_END_MARKER, BASELINE_START_MARKER,
};
use std::path::{Path, PathBuf};
use std::process::Command;

const README_PATH: &str = "README.md";
const BASELINE_FILE_PATH: &str = "benchmarks/original-2020-baseline.json";
const BENCHMARK_FILE_PATH: &str = "benchmarks/paper-grid.json";
const STORED_RUN_COUNT: usize = 195;
const GRID_SETTING_COUNT: usize = 12;
const SETTINGS_THE_ORIGINAL_SOLVED: usize = 10;
const TABLE_HEADER_LINE_COUNT: usize = 2;
const EMPTY_ORIGINAL_CELLS: &str = "| - | - |";

fn workspace_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crate directory has parent")
        .parent()
        .expect("crates directory has workspace root parent")
}

fn repository_file(relative_path: &str) -> PathBuf {
    workspace_root().join(relative_path)
}

fn stored_baseline() -> OriginalBaseline {
    read_original_baseline(&repository_file(BASELINE_FILE_PATH))
        .expect("stored baseline must parse")
}

fn table_lines(rendered: &str) -> Vec<&str> {
    rendered
        .lines()
        .filter(|line| line.starts_with('|'))
        .skip(TABLE_HEADER_LINE_COUNT)
        .collect()
}

#[test]
fn stored_baseline_holds_one_row_per_run_of_the_original_result_files() {
    let baseline = stored_baseline();

    assert_eq!(baseline.rows.len(), STORED_RUN_COUNT);
    for run in &baseline.rows {
        assert!(
            repository_file(&run.instance_file).is_file(),
            "{} is not an instance of this repository",
            run.instance_file
        );
        assert!(run.runtime_seconds > 0.0, "run without a runtime: {run:?}");
        assert!(
            !run.neighborhood_steps.is_empty(),
            "run without steps: {run:?}"
        );
    }
}

#[test]
fn readme_comparison_equals_the_rendering_of_the_two_stored_files() {
    let readme_text =
        std::fs::read_to_string(repository_file(README_PATH)).expect("README must be readable");
    assert_eq!(
        (
            readme_text.matches(BASELINE_START_MARKER).count(),
            readme_text.matches(BASELINE_END_MARKER).count()
        ),
        (1, 1),
        "DRIFT: {README_PATH} must hold exactly one {BASELINE_START_MARKER} and one {BASELINE_END_MARKER}"
    );
    let report = read_paper_grid_report(&repository_file(BENCHMARK_FILE_PATH))
        .expect("stored paper-grid report must parse");
    let rendered = render_baseline_comparison(&report, &stored_baseline());

    let expected_readme = replace_baseline_block(&readme_text, &rendered, Path::new(README_PATH))
        .expect("README must hold both baseline markers in order")
        .expect("README must hold the baseline block");
    assert!(
        expected_readme == readme_text,
        "DRIFT: the comparison between the original-baseline markers in {README_PATH} differs from the rendering of \
         {BASELINE_FILE_PATH} and {BENCHMARK_FILE_PATH}. Do not edit it by hand. Regenerate it without running the \
         solver: cargo run --release -- paper-grid --from-file --update-readme"
    );
}

#[test]
fn comparison_sets_the_matching_run_of_the_original_beside_every_setting_of_the_grid() {
    let report = read_paper_grid_report(&repository_file(BENCHMARK_FILE_PATH))
        .expect("stored paper-grid report must parse");
    let rendered = render_baseline_comparison(&report, &stored_baseline());
    let lines = table_lines(&rendered);

    assert_eq!(lines.len(), GRID_SETTING_COUNT);
    let with_original_run = lines
        .iter()
        .filter(|line| !line.contains(EMPTY_ORIGINAL_CELLS))
        .count();
    assert_eq!(with_original_run, SETTINGS_THE_ORIGINAL_SOLVED);
    // 452 stations at alpha 0.2 and beta 5: 311514 m in 8873.3 s on eight threads, 300 iterations, steps 1, 2, 3.
    assert!(
        lines
            .iter()
            .any(|line| line
                .starts_with("| data/Ins_PT_452_15.dat | 452 | 0.2 | 5 | 311514 | 8873 |"))
    );
}

#[test]
fn setting_without_a_run_of_the_original_shows_no_original_numbers() {
    let report = read_paper_grid_report(&repository_file(BENCHMARK_FILE_PATH))
        .expect("stored paper-grid report must parse");
    let mut baseline = stored_baseline();
    baseline.rows.clear();

    let rendered = render_baseline_comparison(&report, &baseline);
    let lines = table_lines(&rendered);

    assert_eq!(lines.len(), GRID_SETTING_COUNT);
    assert!(lines.iter().all(|line| line.contains(EMPTY_ORIGINAL_CELLS)));
}

#[test]
fn half_a_baseline_block_is_refused_and_a_readme_without_one_is_left_alone() {
    let readme_path = Path::new(README_PATH);

    assert!(
        replace_baseline_block("no markers here", "table", readme_path)
            .expect("a README without the block is not an error")
            .is_none()
    );
    let half_block = format!("text\n{BASELINE_START_MARKER}\nold\n");
    assert!(replace_baseline_block(&half_block, "table", readme_path).is_err());
    let reversed = format!("{BASELINE_END_MARKER}\nold\n{BASELINE_START_MARKER}\n");
    assert!(replace_baseline_block(&reversed, "table", readme_path).is_err());
    let whole_block = format!("{BASELINE_START_MARKER}\nold\n{BASELINE_END_MARKER}\n");
    assert_eq!(
        replace_baseline_block(&whole_block, "table", readme_path).expect("both markers in order"),
        Some(format!(
            "{BASELINE_START_MARKER}\ntable\n{BASELINE_END_MARKER}\n"
        ))
    );
}

#[test]
fn paper_grid_refuses_an_unreadable_baseline_before_it_runs_anything() {
    let directory = std::env::temp_dir().join("bss_original_baseline_refusal");
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("scratch directory must be creatable");
    let readme = directory.join("README.md");
    std::fs::copy(repository_file(README_PATH), &readme).expect("README must be copyable");
    let broken_baseline = directory.join("baseline.json");
    std::fs::write(&broken_baseline, "{\"schema\": \"something-else\"}")
        .expect("scratch file must be writable");

    let output = Command::new(env!("CARGO_BIN_EXE_bss-optimizer"))
        .current_dir(workspace_root())
        .args(["paper-grid", "--from-file", "--update-readme"])
        .arg("--readme")
        .arg(&readme)
        .arg("--baseline")
        .arg(&broken_baseline)
        .output()
        .expect("binary must start");

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "stderr: {stderr}");
    assert!(
        stderr.contains("is not a readable baseline of the original implementation"),
        "stderr: {stderr}"
    );
}
