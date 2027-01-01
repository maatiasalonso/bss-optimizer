use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SMALL_INSTANCE_PATH: &str = "data/PT_V1.dat";
const GEODATA_PATH: &str = "data/geodata.txt";
const COMMITTED_REPORT_PATH: &str = "benchmarks/paper-grid.json";
const COMMITTED_README_PATH: &str = "README.md";
const PANIC_MARKER: &str = "panicked";
const SMALL_INSTANCE_STATION_COUNT: usize = 224;

fn workspace_root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crate directory has parent")
        .parent()
        .expect("crates directory has workspace root parent")
}

fn scratch_directory(test_name: &str) -> PathBuf {
    let directory = std::env::temp_dir().join(format!("bss_cli_inputs_{test_name}"));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).expect("scratch directory must be creatable");
    directory
}

fn path_text(path: &Path) -> &str {
    path.to_str().expect("scratch paths are valid UTF-8")
}

/// Runs the binary with every output (database, receipts, map) sent to a scratch directory.
fn run_command(test_name: &str, subcommand: &str, extra_arguments: &[&str]) -> Output {
    let scratch = scratch_directory(test_name);
    let mut arguments: Vec<String> = vec![
        subcommand.to_string(),
        "--dat-path".to_string(),
        SMALL_INSTANCE_PATH.to_string(),
        "--geo-path".to_string(),
        GEODATA_PATH.to_string(),
        "--db-path".to_string(),
        path_text(&scratch.join("runs.db")).to_string(),
    ];
    if subcommand == "run" {
        arguments.extend([
            "--receipt-dir".to_string(),
            path_text(&scratch.join("receipts")).to_string(),
            "--geojson-path".to_string(),
            path_text(&scratch.join("districts.geojson")).to_string(),
            "--iterations".to_string(),
            "1".to_string(),
        ]);
    }
    arguments.extend(
        extra_arguments
            .iter()
            .map(|argument| (*argument).to_string()),
    );
    Command::new(env!("CARGO_BIN_EXE_bss-optimizer"))
        .current_dir(workspace_root())
        .args(&arguments)
        .output()
        .expect("binary must start")
}

fn assert_refused(output: &Output, expected_text: &str) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "must exit non-zero: {stderr}");
    assert_ne!(output.status.code(), Some(101), "must not panic: {stderr}");
    assert!(!stderr.contains(PANIC_MARKER), "{stderr}");
    assert!(
        stderr.contains(expected_text),
        "missing {expected_text:?} in: {stderr}"
    );
}

#[test]
fn run_rejects_bad_cluster_counts() {
    for bad_value in ["0", "abc"] {
        let output = run_command("run_k", "run", &["-k", bad_value]);
        assert_refused(&output, "--clusters");
    }
}

#[test]
fn run_and_sweep_reject_bad_balance_values() {
    for subcommand in ["run", "sweep"] {
        for bad_value in ["NaN", "inf", "-1"] {
            let argument = format!("--balance={bad_value}");
            let output = run_command("balance", subcommand, &[&argument]);
            assert_refused(&output, "--balance");
        }
    }
}

#[test]
fn run_and_sweep_reject_negative_priority() {
    for subcommand in ["run", "sweep"] {
        let output = run_command("priority", subcommand, &["--priority=-1"]);
        assert_refused(&output, "--priority");
    }
}

#[test]
fn run_rejects_bad_solver_time_limits() {
    for bad_value in ["NaN", "inf", "0", "-1"] {
        let argument = format!("--solver-time-limit={bad_value}");
        let output = run_command("run_limit", "run", &[&argument]);
        assert_refused(&output, "--solver-time-limit");
    }
}

#[test]
fn paper_grid_rejects_bad_solver_time_limits() {
    let scratch = scratch_directory("grid_limit");
    for bad_value in ["NaN", "inf", "0", "-1"] {
        let output = Command::new(env!("CARGO_BIN_EXE_bss-optimizer"))
            .current_dir(workspace_root())
            .args([
                "paper-grid",
                "--quick",
                "--out",
                path_text(&scratch.join("report.json")),
                &format!("--solver-time-limit={bad_value}"),
            ])
            .output()
            .expect("binary must start");
        assert_refused(&output, "--solver-time-limit");
        assert!(!scratch.join("report.json").exists());
    }
}

#[test]
fn run_rejects_cluster_count_above_station_count() {
    let too_many = (SMALL_INSTANCE_STATION_COUNT + 1).to_string();
    let output = run_command("run_k_above_n", "run", &["-k", &too_many]);
    assert_refused(&output, "--clusters");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(&too_many), "{stderr}");
    assert!(
        stderr.contains(&SMALL_INSTANCE_STATION_COUNT.to_string()),
        "{stderr}"
    );
}

#[test]
fn sweep_rejects_every_bad_cluster_entry_with_a_non_zero_exit() {
    let above_station_count = format!("8,{}", SMALL_INSTANCE_STATION_COUNT + 1);
    for bad_list in [
        "abc",
        "0",
        "8,0",
        "8,x,10",
        "",
        "8,,10",
        above_station_count.as_str(),
    ] {
        let output = run_command("sweep_k", "sweep", &["--clusters", bad_list]);
        assert_refused(&output, "--clusters");
    }
}

#[test]
fn quick_without_explicit_out_leaves_the_stored_report_untouched() {
    let scratch = scratch_directory("quick_default_out");
    let stored_report = scratch.join(COMMITTED_REPORT_PATH);
    std::fs::create_dir_all(stored_report.parent().unwrap()).unwrap();
    std::fs::copy(workspace_root().join(COMMITTED_REPORT_PATH), &stored_report).unwrap();
    let before = std::fs::read_to_string(&stored_report).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_bss-optimizer"))
        .args(["paper-grid", "--quick"])
        .current_dir(&scratch)
        .output()
        .expect("binary must start");

    assert_refused(&output, "--quick");
    assert_eq!(std::fs::read_to_string(&stored_report).unwrap(), before);
}

#[test]
fn quick_update_readme_without_explicit_readme_leaves_the_readme_untouched() {
    let scratch = scratch_directory("quick_default_readme");
    let readme = scratch.join(COMMITTED_README_PATH);
    std::fs::copy(workspace_root().join(COMMITTED_README_PATH), &readme).unwrap();
    let before = std::fs::read_to_string(&readme).unwrap();
    let out = scratch.join("report.json");

    let output = Command::new(env!("CARGO_BIN_EXE_bss-optimizer"))
        .args([
            "paper-grid",
            "--quick",
            "--update-readme",
            "--out",
            path_text(&out),
        ])
        .current_dir(&scratch)
        .output()
        .expect("binary must start");

    assert_refused(&output, "--readme");
    assert_eq!(std::fs::read_to_string(&readme).unwrap(), before);
    assert!(!out.exists(), "refusal must come before any run or write");
}
