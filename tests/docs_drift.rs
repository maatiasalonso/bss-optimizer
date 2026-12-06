//! Drift gates: each test fails when a document disagrees with the code or with the stored
//! benchmark file. Every failure message names the file to change and how to regenerate it.
//! The gates compare documents with files in the repository; none of them measures anything,
//! so a different machine or a slow runner cannot break them.

use bss_optimizer::infrastructure::export::{
    read_paper_grid_report, render_markdown_table, replace_between_markers,
};
use bss_optimizer::presentation::Cli;
use clap::CommandFactory;
use std::path::{Path, PathBuf};

const README_PATH: &str = "README.md";
const ARCHITECTURE_PATH: &str = "ARCHITECTURE.md";
const AGENTS_PATH: &str = "AGENTS.md";
const CONTRIBUTING_PATH: &str = "CONTRIBUTING.md";
const LINT_QUOTING_DOCUMENT_PATHS: [&str; 2] = [AGENTS_PATH, CONTRIBUTING_PATH];
const CARGO_TOML_PATH: &str = "Cargo.toml";
const BENCHMARK_FILE_PATH: &str = "benchmarks/paper-grid.json";
const ADR_DIRECTORY_PATH: &str = "docs/adr";
const CI_WORKFLOW_PATH: &str = ".github/workflows/ci.yml";

const LINTS_TABLE_PREFIX: &str = "[lints";
const LINTS_FIRST_TABLE_HEADER: &str = "[lints.rust]";
const TOML_FENCE_OPEN: &str = "```toml";
const FENCE_CLOSE: &str = "```";

const README_OPTIONS_HEADING: &str = "**Options (defaults are those of `run --help`):**";
const README_DEFAULT_MARKER: &str = "(default: ";
const README_INSTANCE_DEFAULT_PREFIX: &str = "the instance";
const RUN_SUBCOMMAND_NAME: &str = "run";
const MINIMUM_README_OPTION_LINES: usize = 8;

const CI_JOB_NAME_LINE: &str = "name: Build, Test & Lint";
const CI_JOB_INDENT: usize = 2;
const CI_RUN_PREFIX: &str = "run:";
const CI_TEST_COMMAND: &str = "cargo test";
const CI_FORMAT_CHECK_COMMAND: &str = "cargo fmt --check";
const CI_CLIPPY_COMMAND: &str = "cargo clippy";
const CI_DENY_WARNINGS_FLAG: &str = "-D warnings";
const CI_CONTINUE_ON_ERROR: &str = "continue-on-error";

const CHECKED_PROSE_PATHS: [&str; 3] = [README_PATH, ARCHITECTURE_PATH, AGENTS_PATH];
const BANNED_WORDS: [&str; 5] = [
    "sota",
    "state-of-the-art",
    "production-grade",
    "sub-second",
    "< 1-second",
];
const MULTIPLIER_CLAIM_WORDS: [&str; 3] = ["faster", "speedup", "quicker"];

fn repository_file(relative_path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative_path)
}

fn read_repository_text(relative_path: &str) -> String {
    std::fs::read_to_string(repository_file(relative_path))
        .unwrap_or_else(|error| panic!("cannot read {relative_path}: {error}"))
}

// Gate 1: README table against the stored benchmark file.

#[test]
fn readme_paper_grid_table_equals_the_rendering_of_the_stored_file() {
    let readme_text = read_repository_text(README_PATH);
    let report = read_paper_grid_report(&repository_file(BENCHMARK_FILE_PATH))
        .unwrap_or_else(|error| panic!("{BENCHMARK_FILE_PATH} does not parse: {error}"));
    let rendered_table = render_markdown_table(&report);
    let expected_readme =
        replace_between_markers(&readme_text, &rendered_table, Path::new(README_PATH))
            .unwrap_or_else(|error| panic!("{README_PATH} lost its paper-grid markers: {error}"));
    assert!(
        expected_readme == readme_text,
        "DRIFT: the table between the paper-grid markers in {README_PATH} differs from the rendering of \
         {BENCHMARK_FILE_PATH}. Do not edit the table by hand. Regenerate it without running the solver: \
         cargo run --release -- paper-grid --from-file --update-readme\n\
         If the stored file itself must change (engine, loader, solver or dependency change, new machine), \
         re-measure with: cargo run --release -- paper-grid --update-readme, \
         then commit {BENCHMARK_FILE_PATH} and {README_PATH} together. See docs/adr/0001-benchmark-protocol.md."
    );
}

// Gate 2: the lints block quoted in AGENTS.md against the lint tables of Cargo.toml.

fn normalized_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect()
}

fn extract_cargo_lint_lines(cargo_text: &str) -> Vec<String> {
    let mut collected_lines: Vec<String> = Vec::new();
    let mut is_inside_lint_tables = false;
    for line in cargo_text.lines().map(str::trim) {
        if line.starts_with('[') {
            is_inside_lint_tables = line.starts_with(LINTS_TABLE_PREFIX);
        }
        if is_inside_lint_tables && !line.is_empty() {
            collected_lines.push(line.to_string());
        }
    }
    collected_lines
}

fn extract_agents_lint_lines(agents_text: &str) -> Vec<String> {
    let mut block_lines: Vec<&str> = Vec::new();
    let mut is_inside_block = false;
    for line in agents_text.lines() {
        if line.trim() == TOML_FENCE_OPEN {
            is_inside_block = true;
            block_lines.clear();
        } else if is_inside_block && line.trim() == FENCE_CLOSE {
            if block_lines
                .iter()
                .any(|candidate| candidate.trim() == LINTS_FIRST_TABLE_HEADER)
            {
                return normalized_lines(&block_lines.join("\n"));
            }
            is_inside_block = false;
        } else if is_inside_block {
            block_lines.push(line);
        }
    }
    Vec::new()
}

#[test]
fn agents_lint_block_equals_cargo_toml_lint_tables() {
    let cargo_lines = extract_cargo_lint_lines(&read_repository_text(CARGO_TOML_PATH));
    assert!(
        !cargo_lines.is_empty(),
        "{CARGO_TOML_PATH} has no [lints.*] tables; the gate would pass on nothing. Restore the lint tables."
    );
    for document_path in LINT_QUOTING_DOCUMENT_PATHS {
        let document_lines = extract_agents_lint_lines(&read_repository_text(document_path));
        assert!(
            !document_lines.is_empty(),
            "{document_path} has no toml block starting at {LINTS_FIRST_TABLE_HEADER}. Quote the lint tables of \
             {CARGO_TOML_PATH} in a toml code block in {document_path}."
        );
        assert!(
            cargo_lines == document_lines,
            "DRIFT: the lints block in {document_path} differs from the [lints] tables in {CARGO_TOML_PATH}.\n\
             {CARGO_TOML_PATH}: {cargo_lines:?}\n{document_path}: {document_lines:?}\n\
             Copy the [lints.*] tables of {CARGO_TOML_PATH} verbatim into the toml block in {document_path}. \
             If the lint change was not intended, revert {CARGO_TOML_PATH} instead."
        );
    }
}

// Gate 3: defaults stated in the README against the clap definition of `run`.

#[derive(Debug, PartialEq, Eq)]
struct ReadmeOptionLine {
    long_flag: String,
    stated_default: Option<String>,
    is_instance_default: bool,
}

fn parse_readme_option_line(line: &str) -> Option<ReadmeOptionLine> {
    let flag_span_start = line.strip_prefix("- `")?;
    let flag_span_end = flag_span_start.find('`')?;
    let long_flag = flag_span_start[..flag_span_end]
        .split(|character: char| character == ',' || character.is_whitespace())
        .find_map(|token| token.strip_prefix("--"))?
        .to_string();
    let stated_default = line.find(README_DEFAULT_MARKER).map(|marker_at| {
        let after_marker = &line[marker_at + README_DEFAULT_MARKER.len()..];
        let default_text = after_marker.split(')').next().unwrap_or(after_marker);
        default_text.trim().trim_matches('`').to_string()
    });
    let is_instance_default = stated_default
        .as_deref()
        .is_some_and(|text| text.starts_with(README_INSTANCE_DEFAULT_PREFIX));
    Some(ReadmeOptionLine {
        long_flag,
        stated_default,
        is_instance_default,
    })
}

fn readme_run_option_lines(readme_text: &str) -> Vec<ReadmeOptionLine> {
    readme_text
        .lines()
        .skip_while(|line| line.trim() != README_OPTIONS_HEADING)
        .skip(1)
        .skip_while(|line| line.trim().is_empty())
        .take_while(|line| line.starts_with("- "))
        .filter_map(parse_readme_option_line)
        .collect()
}

// Reason: outer None means the flag is absent, inner None means it has no default.
#[allow(clippy::option_option)]
fn clap_default_of_run_option(long_flag: &str) -> Option<Option<String>> {
    let command = Cli::command();
    let run_command = command.find_subcommand(RUN_SUBCOMMAND_NAME)?;
    let argument = run_command
        .get_arguments()
        .find(|candidate| candidate.get_long() == Some(long_flag))?;
    Some(
        argument
            .get_default_values()
            .first()
            .map(|value| value.to_string_lossy().to_string()),
    )
}

#[test]
fn readme_run_option_defaults_equal_the_clap_definition() {
    let option_lines = readme_run_option_lines(&read_repository_text(README_PATH));
    assert!(
        option_lines.len() >= MINIMUM_README_OPTION_LINES,
        "{README_PATH} lists only {} options under {README_OPTIONS_HEADING:?}; expected at least \
         {MINIMUM_README_OPTION_LINES}. Restore the heading and the one-line-per-option list.",
        option_lines.len()
    );
    for option_line in &option_lines {
        let clap_default = clap_default_of_run_option(&option_line.long_flag).unwrap_or_else(|| {
            panic!(
                "DRIFT: {README_PATH} documents --{} for run but src/presentation/cli.rs has no such option. \
                 Remove or rename the line in {README_PATH}.",
                option_line.long_flag
            )
        });
        if option_line.is_instance_default || option_line.stated_default.is_none() {
            assert!(
                clap_default.is_none(),
                "DRIFT: --{} has the clap default {clap_default:?} but {README_PATH} says it has none \
                 (instance value or unlimited). Write (default: <value>) on that line in {README_PATH}, \
                 or remove default_value from src/presentation/cli.rs.",
                option_line.long_flag
            );
        } else {
            assert_eq!(
                clap_default, option_line.stated_default,
                "DRIFT: default of --{} differs between src/presentation/cli.rs (left) and {README_PATH} \
                 (right). Update the (default: ...) text of that option in {README_PATH}, or revert the \
                 default_value in src/presentation/cli.rs.",
                option_line.long_flag
            );
        }
    }
}

// Gate 4: unmeasured claims are banned from the prose.

fn is_word_character(character: char) -> bool {
    character.is_alphanumeric()
}

fn contains_banned_word(lowercase_text: &str, banned_word: &str) -> bool {
    lowercase_text.match_indices(banned_word).any(|(start, _)| {
        let before = lowercase_text[..start].chars().next_back();
        let after = lowercase_text[start + banned_word.len()..].chars().next();
        let starts_on_word_boundary = !before.is_some_and(is_word_character);
        let ends_on_word_boundary = !after.is_some_and(is_word_character);
        starts_on_word_boundary && ends_on_word_boundary
    })
}

/// Matches "40x faster", "3.5 x speedup", "12× quicker": a number, an x, then a comparison word.
fn contains_multiplier_claim(lowercase_text: &str) -> bool {
    let characters: Vec<char> = lowercase_text.chars().collect();
    (0..characters.len()).any(|position| {
        let is_times_sign = characters[position] == 'x' || characters[position] == '×';
        if !is_times_sign {
            return false;
        }
        let mut before = position;
        while before > 0 && characters[before - 1] == ' ' {
            before -= 1;
        }
        let follows_number = before > 0 && characters[before - 1].is_ascii_digit();
        let after_text: String = characters[position + 1..].iter().collect();
        let trimmed_after = after_text.trim_start();
        follows_number
            && MULTIPLIER_CLAIM_WORDS
                .iter()
                .any(|claim_word| trimmed_after.starts_with(claim_word))
    })
}

fn find_unmeasured_claims(text: &str) -> Vec<String> {
    let lowercase_text = text.to_lowercase();
    let mut claims: Vec<String> = BANNED_WORDS
        .iter()
        .filter(|banned_word| contains_banned_word(&lowercase_text, banned_word))
        .map(|banned_word| (*banned_word).to_string())
        .collect();
    if contains_multiplier_claim(&lowercase_text) {
        claims.push("<number>x faster / speedup".to_string());
    }
    claims
}

#[test]
fn prose_documents_make_no_unmeasured_claims() {
    for path in CHECKED_PROSE_PATHS {
        let claims = find_unmeasured_claims(&read_repository_text(path));
        assert!(
            claims.is_empty(),
            "UNMEASURED CLAIM in {path}: {claims:?}. Delete it from {path}, or replace it with a number that \
             benchmarks/paper-grid.json holds and say which row it comes from. Speed and quality claims \
             must come from the stored file; see docs/adr/0001-benchmark-protocol.md."
        );
    }
}

#[test]
fn claim_matcher_flags_claims_and_spares_honest_negations() {
    for claim in [
        "It is 40x faster than the paper.",
        "a 3.5 x speedup",
        "12× quicker",
        "A SOTA engine",
        "State-of-the-Art solver",
        "Production-Grade code",
        "runs sub-second",
        "takes < 1-second",
    ] {
        assert!(
            !find_unmeasured_claims(claim).is_empty(),
            "matcher missed: {claim}"
        );
    }
    for honest in [
        "so no speedup ratio is claimed",
        "Do not add speedup multipliers or superlatives",
        "Minnesota and max faster lanes",
    ] {
        assert!(
            find_unmeasured_claims(honest).is_empty(),
            "matcher fired on: {honest}"
        );
    }
}

// Gate 5: every ADR is linked from ARCHITECTURE.md.

#[test]
// Reason: ADR files are lowercase .md by repository convention.
#[allow(clippy::case_sensitive_file_extension_comparisons)]
fn every_adr_is_linked_from_architecture() {
    let architecture_text = read_repository_text(ARCHITECTURE_PATH);
    let mut adr_file_names: Vec<String> = std::fs::read_dir(repository_file(ADR_DIRECTORY_PATH))
        .unwrap_or_else(|error| panic!("cannot read {ADR_DIRECTORY_PATH}: {error}"))
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|file_name| file_name.ends_with(".md"))
        .collect();
    adr_file_names.sort();
    assert!(
        !adr_file_names.is_empty(),
        "{ADR_DIRECTORY_PATH} has no ADR files; the gate would pass on nothing."
    );
    for adr_file_name in adr_file_names {
        let link_target = format!("({ADR_DIRECTORY_PATH}/{adr_file_name})");
        assert!(
            architecture_text.contains(&link_target),
            "DRIFT: {ADR_DIRECTORY_PATH}/{adr_file_name} is not linked from {ARCHITECTURE_PATH}. Add a markdown \
             link {link_target} in the Measurement section of {ARCHITECTURE_PATH}."
        );
    }
}

// Gate 6: the CI workflow still runs the checks under its job name.

fn indentation_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn job_block_named(workflow_text: &str, job_name_line: &str) -> Option<Vec<String>> {
    let lines: Vec<&str> = workflow_text.lines().collect();
    let name_at = lines.iter().position(|line| line.trim() == job_name_line)?;
    let job_start = (0..name_at).rev().find(|&index| {
        !lines[index].trim().is_empty() && indentation_of(lines[index]) == CI_JOB_INDENT
    })?;
    let job_end = (name_at..lines.len())
        .find(|&index| {
            !lines[index].trim().is_empty()
                && !lines[index].trim_start().starts_with('#')
                && indentation_of(lines[index]) <= CI_JOB_INDENT
                && index > job_start
        })
        .unwrap_or(lines.len());
    Some(
        lines[job_start..job_end]
            .iter()
            .map(|line| (*line).to_string())
            .collect(),
    )
}

fn run_commands_of(job_lines: &[String]) -> Vec<String> {
    job_lines
        .iter()
        .filter_map(|line| line.trim().strip_prefix(CI_RUN_PREFIX))
        .map(|command| command.trim().to_string())
        .collect()
}

#[test]
fn ci_workflow_keeps_its_test_and_clippy_job_strict() {
    let workflow_text = read_repository_text(CI_WORKFLOW_PATH);
    let job_lines = job_block_named(&workflow_text, CI_JOB_NAME_LINE).unwrap_or_else(|| {
        panic!(
            "GATE WEAKENED: {CI_WORKFLOW_PATH} has no job with {CI_JOB_NAME_LINE:?}. The required status check \
             of the master ruleset is named after it. Restore the job name, or change the ruleset and this \
             test together in a pull request that explains why."
        )
    });
    let run_commands = run_commands_of(&job_lines);
    assert!(
        run_commands.iter().any(|command| command.starts_with(CI_TEST_COMMAND)),
        "GATE WEAKENED: job {CI_JOB_NAME_LINE:?} in {CI_WORKFLOW_PATH} no longer runs {CI_TEST_COMMAND}. \
         Restore a step with run: {CI_TEST_COMMAND}."
    );
    assert!(
        run_commands.iter().any(|command| command.starts_with(CI_FORMAT_CHECK_COMMAND)),
        "GATE WEAKENED: job {CI_JOB_NAME_LINE:?} in {CI_WORKFLOW_PATH} no longer runs {CI_FORMAT_CHECK_COMMAND}. \
         Restore a step with run: {CI_FORMAT_CHECK_COMMAND}."
    );
    assert!(
        run_commands.iter().any(|command| {
            command.starts_with(CI_CLIPPY_COMMAND) && command.contains(CI_DENY_WARNINGS_FLAG)
        }),
        "GATE WEAKENED: job {CI_JOB_NAME_LINE:?} in {CI_WORKFLOW_PATH} no longer runs \
         {CI_CLIPPY_COMMAND} with {CI_DENY_WARNINGS_FLAG}. Restore: run: cargo clippy -- {CI_DENY_WARNINGS_FLAG}."
    );
    let has_continue_on_error = workflow_text
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .any(|line| line.contains(CI_CONTINUE_ON_ERROR));
    assert!(
        !has_continue_on_error,
        "GATE WEAKENED: {CI_WORKFLOW_PATH} contains {CI_CONTINUE_ON_ERROR}, which lets a failing step pass. \
         Remove it."
    );
}
