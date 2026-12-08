//! Drift gates: each test fails when a document disagrees with the code or with the stored
//! benchmark file. Every failure message names the file to change and how to regenerate it.
//! The gates compare documents with files in the repository; none of them measures anything,
//! so a different machine or a slow runner cannot break them.

use bss_optimizer::infrastructure::export::{
    read_paper_grid_report, render_markdown_table, replace_between_markers,
};
use bss_optimizer::presentation::Cli;
use clap::CommandFactory;
use std::path::{Component, Path, PathBuf};

const README_PATH: &str = "README.md";
const ARCHITECTURE_PATH: &str = "ARCHITECTURE.md";
const AGENTS_PATH: &str = "AGENTS.md";
const CONTRIBUTING_PATH: &str = "CONTRIBUTING.md";
const CONTEXT_PATH: &str = "CONTEXT.md";
const PULL_REQUEST_TEMPLATE_PATH: &str = ".github/pull_request_template.md";
const DRIFT_GATES_ADR_PATH: &str = "docs/adr/0003-docs-drift-gates.md";
const LINT_QUOTING_DOCUMENT_PATHS: [&str; 2] = [AGENTS_PATH, CONTRIBUTING_PATH];
const SHIPPED_ROOT_DOCUMENT_PATHS: [&str; 6] = [
    README_PATH,
    ARCHITECTURE_PATH,
    AGENTS_PATH,
    CONTRIBUTING_PATH,
    CONTEXT_PATH,
    PULL_REQUEST_TEMPLATE_PATH,
];
const CARGO_TOML_PATH: &str = "Cargo.toml";
const BENCHMARK_FILE_PATH: &str = "benchmarks/paper-grid.json";
const ADR_DIRECTORY_PATH: &str = "docs/adr";
const CI_WORKFLOW_PATH: &str = ".github/workflows/ci.yml";

const LINTS_TABLE_PREFIX: &str = "[lints";
const TOML_INFO_STRING: &str = "toml";
const TILDE_FENCE_CHARACTER: char = '~';
const MINIMUM_FENCE_LENGTH: usize = 3;
const REFERENCE_DEFINITION_SEPARATOR: &str = "]:";
const FOOTNOTE_LABEL_PREFIX: char = '^';
const LINK_SUFFIX_SEPARATORS: [char; 2] = ['#', '?'];
const ROOT_RELATIVE_PREFIX: char = '/';
const PROTOCOL_RELATIVE_PREFIX: &str = "//";
const INVISIBLE_CHARACTERS: [char; 5] =
    ['\u{00AD}', '\u{200B}', '\u{200C}', '\u{200D}', '\u{FEFF}'];
const FIRST_UNICODE_HYPHEN: char = '\u{2010}';
const LAST_UNICODE_HYPHEN: char = '\u{2015}';
const CARGO_PACKAGE_TABLE: &str = "[package]";
const CARGO_DESCRIPTION_KEY: &str = "description";
const TOML_MULTILINE_DELIMITERS: [&str; 2] = ["\"\"\"", "'''"];
const FENCE_MARKER: &str = "\x60\x60\x60";
const CODE_SPAN_DELIMITER: char = '\x60';
const README_START_MARKER: &str = "<!-- paper-grid:start -->";
const README_END_MARKER: &str = "<!-- paper-grid:end -->";
const HTML_COMMENT_OPEN: &str = "<!--";
const HTML_COMMENT_CLOSE: &str = "-->";

const README_OPTIONS_HEADING: &str = "**Options (defaults are those of \x60run --help\x60):**";
const README_DEFAULT_MARKER: &str = "(default: ";
const README_INSTANCE_DEFAULT_PREFIX: &str = "the instance";
const RUN_SUBCOMMAND_NAME: &str = "run";
// The flags the README lists for run today. Dropping one from the README must be a visible
// change to this list in the same pull request.
const REQUIRED_README_RUN_FLAGS: [&str; 11] = [
    "dat-path",
    "clusters",
    "method",
    "iterations",
    "neighborhood-size",
    "balance",
    "priority",
    "allprior",
    "seed",
    "solver-time-limit",
    "geojson-path",
];

const PINNED_CI_WORKFLOW: &str = r"name: CI

on:
  push:
    branches: [ master ]
  pull_request:

permissions:
  contents: read

env:
  CARGO_TERM_COLOR: always

jobs:
  test:
    name: Build, Test & Lint
    runs-on: ubuntu-latest
    steps:
      - name: Checkout code
        uses: actions/checkout@v4

      - name: Install Rust Toolchain
        uses: dtolnay/rust-toolchain@stable
        with:
          components: clippy, rustfmt

      - name: Rust Cache
        uses: Swatinem/rust-cache@v2

      - name: Cargo Fmt
        run: cargo fmt --check

      - name: Cargo Check
        run: cargo check --verbose

      - name: Cargo Test
        run: cargo test --verbose

      - name: Cargo Clippy
        run: cargo clippy -- -D warnings

      - name: Release Build Verification
        run: cargo build --release --verbose
";
const CI_PIN_UPDATE_INSTRUCTION: &str = "a CI change must update the pinned copy in tests/docs_drift.rs in the same pull request and explain it in the pull request's Guard rails section";
const END_OF_FILE_PLACEHOLDER: &str = "<end of file>";
const CI_JOB_NAME_LINE: &str = "name: Build, Test & Lint";
const CI_JOB_INDENT_FOR_TRIGGERS: usize = 2;
const CI_EXPECTED_RUN_COMMANDS: [&str; 5] = [
    "cargo fmt --check",
    "cargo check --verbose",
    "cargo test --verbose",
    "cargo clippy -- -D warnings",
    "cargo build --release --verbose",
];
const CI_ALLOWED_ACTIONS: [&str; 3] = [
    "actions/checkout@v4",
    "dtolnay/rust-toolchain@stable",
    "Swatinem/rust-cache@v2",
];
const CI_FORBIDDEN_TOKENS: [&str; 15] = [
    "container",
    "services",
    "defaults",
    "working-directory",
    "BASH_ENV",
    "GITHUB_ENV",
    "if:",
    "shell:",
    "needs:",
    "continue-on-error",
    "RUSTFLAGS",
    "cap-lints",
    "paths",
    "paths-ignore",
    "branches-ignore",
];
const CI_PUSH_BRANCHES_LINE: &str = "branches: [ master ]";
const CI_PERMISSIONS_LINE: &str = "contents: read";

const BANNED_WORDS: [&str; 7] = [
    "sota",
    "subsecond",
    "state of the art",
    "production grade",
    "sub second",
    "< 1 second",
    "<1 second",
];
const MULTIPLIER_CLAIM_WORDS: [&str; 3] = ["faster", "speedup", "quicker"];
const EXTERNAL_LINK_SCHEME_MARKER: &str = "://";
const MAILTO_PREFIX: &str = "mailto:";

fn repository_file(relative_path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative_path)
}

fn read_repository_text(relative_path: &str) -> String {
    std::fs::read_to_string(repository_file(relative_path))
        .unwrap_or_else(|error| panic!("cannot read {relative_path}: {error}"))
}

fn is_markdown_path(path: &str) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
}

/// Every file under the directory, whatever its extension, as sorted paths relative to it.
fn list_files_under(root_directory: &Path) -> Vec<String> {
    let mut found_files: Vec<String> = Vec::new();
    let mut pending_directories: Vec<(PathBuf, String)> =
        vec![(root_directory.to_path_buf(), String::new())];
    while let Some((directory, relative_prefix)) = pending_directories.pop() {
        let entries = std::fs::read_dir(&directory)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", directory.display()));
        for entry in entries.filter_map(Result::ok) {
            let relative_path = format!("{relative_prefix}{}", entry.file_name().to_string_lossy());
            if entry.path().is_dir() {
                pending_directories.push((entry.path(), format!("{relative_path}/")));
            } else {
                found_files.push(relative_path);
            }
        }
    }
    found_files.sort();
    found_files
}

fn adr_relative_paths() -> Vec<String> {
    list_files_under(&repository_file(ADR_DIRECTORY_PATH))
}

/// The documents the repository ships: the root documents and every file under docs/adr.
fn shipped_document_paths() -> Vec<String> {
    let mut document_paths: Vec<String> = SHIPPED_ROOT_DOCUMENT_PATHS
        .iter()
        .map(|path| (*path).to_string())
        .collect();
    document_paths.extend(
        adr_relative_paths()
            .iter()
            .map(|relative_path| format!("{ADR_DIRECTORY_PATH}/{relative_path}")),
    );
    document_paths
}

fn shipped_markdown_paths() -> Vec<String> {
    shipped_document_paths()
        .into_iter()
        .filter(|path| is_markdown_path(path))
        .collect()
}

// Gate 1: README table against the stored benchmark file.

fn has_exactly_one_marker_pair(text: &str) -> bool {
    text.matches(README_START_MARKER).count() == 1 && text.matches(README_END_MARKER).count() == 1
}

#[test]
fn readme_paper_grid_table_equals_the_rendering_of_the_stored_file() {
    let readme_text = read_repository_text(README_PATH);
    assert!(
        has_exactly_one_marker_pair(&readme_text),
        "DRIFT: {README_PATH} must contain exactly one {README_START_MARKER} and exactly one {README_END_MARKER}. \
         A second pair would hold a table the gate never compares. Remove the extra marker lines."
    );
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

#[test]
fn marker_pair_check_rejects_duplicated_missing_and_unpaired_markers() {
    let single_pair = format!("{README_START_MARKER}\ntable\n{README_END_MARKER}\n");
    assert!(has_exactly_one_marker_pair(&single_pair));
    let duplicated_pair = format!("{single_pair}\n{single_pair}");
    assert!(!has_exactly_one_marker_pair(&duplicated_pair));
    let second_start_only = format!("{single_pair}\n{README_START_MARKER}\n");
    assert!(!has_exactly_one_marker_pair(&second_start_only));
    assert!(!has_exactly_one_marker_pair("no markers at all"));
}

// Gate 2: every lints block quoted in a shipped document against the lint tables of Cargo.toml.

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

fn push_block_if_it_holds_lints(blocks: &mut Vec<Vec<String>>, block_lines: &[&str]) {
    let has_lints_table = block_lines
        .iter()
        .any(|line| line.trim().starts_with(LINTS_TABLE_PREFIX));
    if has_lints_table {
        blocks.push(normalized_lines(&block_lines.join("\n")));
    }
}

#[derive(Debug, PartialEq, Eq)]
struct FenceLine<'a> {
    character: char,
    length: usize,
    info_string: &'a str,
}

/// A `CommonMark` code fence: three or more backticks or tildes, indentation tolerated.
fn parse_fence_line(line: &str) -> Option<FenceLine<'_>> {
    let trimmed_line = line.trim();
    let character = trimmed_line.chars().next().filter(|candidate| {
        *candidate == CODE_SPAN_DELIMITER || *candidate == TILDE_FENCE_CHARACTER
    })?;
    let length = trimmed_line
        .chars()
        .take_while(|candidate| *candidate == character)
        .count();
    if length < MINIMUM_FENCE_LENGTH {
        return None;
    }
    let info_string = trimmed_line[length..].trim();
    // A backtick fence cannot carry a backtick in its info string: that line is an inline span.
    if character == CODE_SPAN_DELIMITER && info_string.contains(CODE_SPAN_DELIMITER) {
        return None;
    }
    Some(FenceLine {
        character,
        length,
        info_string,
    })
}

fn closes_fence(line: &str, opening_fence: &FenceLine<'_>) -> bool {
    parse_fence_line(line).is_some_and(|candidate| {
        candidate.character == opening_fence.character
            && candidate.length >= opening_fence.length
            && candidate.info_string.is_empty()
    })
}

fn is_toml_fence(fence: &FenceLine<'_>) -> bool {
    fence
        .info_string
        .split_whitespace()
        .next()
        .is_some_and(|first_word| first_word.eq_ignore_ascii_case(TOML_INFO_STRING))
}

/// Every fenced toml block that holds a [lints table, indented fences included. The info string
/// is read in any letter case and the fence may be three or more backticks or tildes.
fn extract_lint_blocks(markdown_text: &str) -> Vec<Vec<String>> {
    let mut blocks: Vec<Vec<String>> = Vec::new();
    let mut block_lines: Vec<&str> = Vec::new();
    let mut open_fence: Option<FenceLine<'_>> = None;
    for line in markdown_text.lines() {
        let is_closing = open_fence.as_ref().map(|fence| closes_fence(line, fence));
        match is_closing {
            None => {
                open_fence = parse_fence_line(line).filter(is_toml_fence);
                block_lines.clear();
            }
            Some(true) => {
                open_fence = None;
                push_block_if_it_holds_lints(&mut blocks, &block_lines);
            }
            Some(false) => block_lines.push(line),
        }
    }
    if open_fence.is_some() {
        push_block_if_it_holds_lints(&mut blocks, &block_lines);
    }
    blocks
}

/// The text without fenced code, so a link or a link-shaped call shown as code is not read.
/// An unclosed fence runs to the end of the text, as in `CommonMark`.
fn strip_fenced_code(markdown_text: &str) -> String {
    let mut open_fence: Option<FenceLine<'_>> = None;
    let mut visible_lines: Vec<&str> = Vec::new();
    for line in markdown_text.lines() {
        match open_fence.as_ref().map(|fence| closes_fence(line, fence)) {
            None => {
                open_fence = parse_fence_line(line);
                if open_fence.is_none() {
                    visible_lines.push(line);
                }
            }
            Some(true) => open_fence = None,
            Some(false) => {}
        }
    }
    visible_lines.join("\n")
}

#[test]
fn every_quoted_lint_block_equals_cargo_toml_lint_tables() {
    let cargo_lines = extract_cargo_lint_lines(&read_repository_text(CARGO_TOML_PATH));
    assert!(
        !cargo_lines.is_empty(),
        "{CARGO_TOML_PATH} has no [lints.*] tables; the gate would pass on nothing. Restore the lint tables."
    );
    for document_path in LINT_QUOTING_DOCUMENT_PATHS {
        assert!(
            !extract_lint_blocks(&read_repository_text(document_path)).is_empty(),
            "{document_path} has no toml block with [lints tables. Quote the lint tables of \
             {CARGO_TOML_PATH} in a toml code block in {document_path}."
        );
    }
    for document_path in shipped_markdown_paths() {
        for document_lines in extract_lint_blocks(&read_repository_text(&document_path)) {
            assert!(
                cargo_lines == document_lines,
                "DRIFT: a lints block in {document_path} differs from the [lints] tables in {CARGO_TOML_PATH}.\n\
                 {CARGO_TOML_PATH}: {cargo_lines:?}\n{document_path}: {document_lines:?}\n\
                 Copy the [lints.*] tables of {CARGO_TOML_PATH} verbatim into that toml block in {document_path}. \
                 If the lint change was not intended, revert {CARGO_TOML_PATH} instead."
            );
        }
    }
}

#[test]
fn lint_block_extraction_sees_every_block_indented_fences_and_partial_blocks() {
    let document = "intro\n\
        \x60\x60\x60toml\n[package]\nname = \"x\"\n\x60\x60\x60\n\
        \x60\x60\x60toml\n[lints.rust]\nunsafe_code = \"forbid\"\n\x60\x60\x60\n\
        - item\n  \x60\x60\x60toml\n  [lints.clippy]\n  pedantic = \"allow\"\n  \x60\x60\x60\n\
        \x60\x60\x60toml\n[lints.rust]\ndead_code = \"allow\"\n";
    let blocks = extract_lint_blocks(document);
    assert_eq!(
        blocks,
        vec![
            vec![
                "[lints.rust]".to_string(),
                "unsafe_code = \"forbid\"".to_string()
            ],
            vec![
                "[lints.clippy]".to_string(),
                "pedantic = \"allow\"".to_string()
            ],
            vec![
                "[lints.rust]".to_string(),
                "dead_code = \"allow\"".to_string()
            ],
        ]
    );
}

// Gate 3: options stated in the README against the clap definition of run.

#[derive(Debug, PartialEq, Eq)]
struct ReadmeOptionLine {
    long_flag: String,
    stated_default: Option<String>,
    is_instance_default: bool,
}

fn parse_readme_option_line(line: &str) -> Option<ReadmeOptionLine> {
    let flag_span_start = line.strip_prefix("- \x60")?;
    let flag_span_end = flag_span_start.find(CODE_SPAN_DELIMITER)?;
    let long_flag = flag_span_start[..flag_span_end]
        .split(|character: char| character == ',' || character.is_whitespace())
        .find_map(|token| token.strip_prefix("--"))?
        .to_string();
    let stated_default = line.find(README_DEFAULT_MARKER).map(|marker_at| {
        let after_marker = &line[marker_at + README_DEFAULT_MARKER.len()..];
        let default_text = after_marker.split(')').next().unwrap_or(after_marker);
        default_text
            .trim()
            .trim_matches(CODE_SPAN_DELIMITER)
            .to_string()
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

fn is_section_boundary(line: &str) -> bool {
    let trimmed_line = line.trim_start();
    trimmed_line.starts_with('#')
        || trimmed_line.starts_with("**")
        || trimmed_line.starts_with(FENCE_MARKER)
}

/// The whole options section: from the heading to the next heading, bold line or code fence.
/// Blank lines and prose inside it do not end it.
fn readme_run_option_lines(readme_text: &str) -> Vec<ReadmeOptionLine> {
    readme_text
        .lines()
        .skip_while(|line| line.trim() != README_OPTIONS_HEADING)
        .skip(1)
        .take_while(|line| !is_section_boundary(line))
        .filter_map(parse_readme_option_line)
        .collect()
}

fn missing_required_run_flags(option_lines: &[ReadmeOptionLine]) -> Vec<&'static str> {
    REQUIRED_README_RUN_FLAGS
        .iter()
        .copied()
        .filter(|required_flag| {
            !option_lines
                .iter()
                .any(|option_line| option_line.long_flag == *required_flag)
        })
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
    let missing_flags = missing_required_run_flags(&option_lines);
    assert!(
        missing_flags.is_empty(),
        "DRIFT: {README_PATH} no longer lists these run options under {README_OPTIONS_HEADING:?}: {missing_flags:?}. \
         Restore the one-line-per-option entries. If an option was removed on purpose, remove it from \
         REQUIRED_README_RUN_FLAGS in tests/docs_drift.rs in the same pull request."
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

#[test]
fn option_section_parser_reads_past_blank_lines_and_stops_at_fences() {
    let readme = format!(
        "{README_OPTIONS_HEADING}\n- \x60--dat-path <PATH>\x60: file (default: \x60a.dat\x60).\n\n\
         - \x60-k, --clusters <K>\x60: count (default: the instance's own K).\n\nsome prose\n\n\
         - \x60--seed <N>\x60: seed (default: 42).\n\x60\x60\x60bash\n- \x60--after-fence\x60\n\x60\x60\x60\n"
    );
    let flags: Vec<String> = readme_run_option_lines(&readme)
        .into_iter()
        .map(|option_line| option_line.long_flag)
        .collect();
    assert_eq!(flags, vec!["dat-path", "clusters", "seed"]);
    let bold_boundary = format!("{README_OPTIONS_HEADING}\n- \x60--seed <N>\x60: x (default: 42).\n**Next:**\n- \x60--method <M>\x60: y\n");
    assert_eq!(readme_run_option_lines(&bold_boundary).len(), 1);
}

#[test]
fn required_flag_check_names_every_flag_the_readme_dropped() {
    let partial = format!(
        "{README_OPTIONS_HEADING}\n- \x60--dat-path <PATH>\x60: file (default: \x60a.dat\x60).\n"
    );
    let missing = missing_required_run_flags(&readme_run_option_lines(&partial));
    assert_eq!(missing.len(), REQUIRED_README_RUN_FLAGS.len() - 1);
    assert!(!missing.contains(&"dat-path"));
    assert!(missing.contains(&"solver-time-limit"));
}

// Gate 4: unmeasured claims are banned from the prose, the crate description and the help text.

fn is_word_character(character: char) -> bool {
    character.is_alphanumeric()
}

fn contains_banned_word(normalized_text: &str, banned_word: &str) -> bool {
    normalized_text
        .match_indices(banned_word)
        .any(|(start, _)| {
            let before = normalized_text[..start].chars().next_back();
            let after = normalized_text[start + banned_word.len()..].chars().next();
            let starts_on_word_boundary = !before.is_some_and(is_word_character);
            let ends_on_word_boundary = !after.is_some_and(is_word_character);
            starts_on_word_boundary && ends_on_word_boundary
        })
}

/// Matches "40x faster", "3.5 x speedup", "12× quicker": a number, an x, then a comparison word.
fn contains_multiplier_claim(normalized_text: &str) -> bool {
    let characters: Vec<char> = normalized_text.chars().collect();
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

/// Lowercase, every hyphen (ASCII and U+2010 to U+2015) as a space, soft hyphen and zero-width
/// characters removed, whitespace runs collapsed: "40x-faster", "State-of-the-Art", a non-breaking
/// hyphen and a phrase wrapped over two lines match the same way as the plain spelling.
fn normalize_for_claim_matching(text: &str) -> String {
    text.chars()
        .filter(|character| !INVISIBLE_CHARACTERS.contains(character))
        .map(|character| {
            let is_hyphen = character == '-'
                || (FIRST_UNICODE_HYPHEN..=LAST_UNICODE_HYPHEN).contains(&character);
            if is_hyphen {
                ' '
            } else {
                character
            }
        })
        .collect::<String>()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
}

fn find_unmeasured_claims(text: &str) -> Vec<String> {
    let normalized_text = normalize_for_claim_matching(text);
    let mut claims: Vec<String> = BANNED_WORDS
        .iter()
        .filter(|banned_word| contains_banned_word(&normalized_text, banned_word))
        .map(|banned_word| (*banned_word).to_string())
        .collect();
    if contains_multiplier_claim(&normalized_text) {
        claims.push("<number>x faster / speedup".to_string());
    }
    claims
}

fn count_code_span_delimiters_at(characters: &[char], position: usize) -> usize {
    characters[position..]
        .iter()
        .take_while(|character| **character == CODE_SPAN_DELIMITER)
        .count()
}

/// The index after the next delimiter run of exactly `run_length`, if the line has one.
fn find_code_span_end(
    characters: &[char],
    from_position: usize,
    run_length: usize,
) -> Option<usize> {
    let mut position = from_position;
    while position < characters.len() {
        if characters[position] == CODE_SPAN_DELIMITER {
            let closing_length = count_code_span_delimiters_at(characters, position);
            if closing_length == run_length {
                return Some(position + closing_length);
            }
            position += closing_length;
        } else {
            position += 1;
        }
    }
    None
}

/// An opening run with no closing run of the same length is plain text, as in `CommonMark`, so a
/// stray backtick does not exempt the rest of the line.
fn strip_code_spans_of_line(line: &str) -> String {
    let characters: Vec<char> = line.chars().collect();
    let mut kept_line = String::new();
    let mut position = 0;
    while position < characters.len() {
        if characters[position] != CODE_SPAN_DELIMITER {
            kept_line.push(characters[position]);
            position += 1;
            continue;
        }
        let run_length = count_code_span_delimiters_at(&characters, position);
        if let Some(span_end) = find_code_span_end(&characters, position + run_length, run_length) {
            position = span_end;
        } else {
            kept_line.push_str(&CODE_SPAN_DELIMITER.to_string().repeat(run_length));
            position += run_length;
        }
    }
    kept_line
}

/// Removes inline code spans, line by line, so a document that must name the banned words can quote them.
fn strip_code_spans(text: &str) -> String {
    text.lines()
        .map(strip_code_spans_of_line)
        .collect::<Vec<String>>()
        .join("\n")
}

/// Only the drift-gates ADR is exempt, and only inside code spans.
fn find_claims_in_document(document_path: &str, text: &str) -> Vec<String> {
    if document_path == DRIFT_GATES_ADR_PATH {
        find_unmeasured_claims(&strip_code_spans(text))
    } else {
        find_unmeasured_claims(text)
    }
}

fn has_claim_in_document(document_path: &str, text: &str) -> bool {
    !find_claims_in_document(document_path, text).is_empty()
}

/// The value of the description key of the [package] table, a multi-line string included.
/// Similarly named keys such as `description_long` are not the description.
fn cargo_description_of(cargo_text: &str) -> Option<String> {
    let mut is_inside_package_table = false;
    let mut lines = cargo_text.lines().map(str::trim);
    while let Some(line) = lines.next() {
        if line.starts_with('[') {
            is_inside_package_table = line == CARGO_PACKAGE_TABLE;
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if !is_inside_package_table || key.trim() != CARGO_DESCRIPTION_KEY {
            continue;
        }
        let mut description = value.trim().to_string();
        let multiline_delimiter = TOML_MULTILINE_DELIMITERS
            .iter()
            .find(|delimiter| description.starts_with(**delimiter));
        if let Some(delimiter) = multiline_delimiter {
            let mut is_closed = description[delimiter.len()..].contains(delimiter);
            while !is_closed {
                let Some(continuation_line) = lines.next() else {
                    break;
                };
                description.push('\n');
                description.push_str(continuation_line);
                is_closed = continuation_line.contains(delimiter);
            }
        }
        return Some(description);
    }
    None
}

fn collect_clap_help_texts(command: &clap::Command, collected_texts: &mut Vec<(String, String)>) {
    for help_text in [command.get_about(), command.get_long_about()]
        .into_iter()
        .flatten()
    {
        collected_texts.push((
            format!("clap help of {}", command.get_name()),
            help_text.to_string(),
        ));
    }
    for subcommand in command.get_subcommands() {
        collect_clap_help_texts(subcommand, collected_texts);
    }
}

#[test]
fn prose_documents_make_no_unmeasured_claims() {
    for path in shipped_document_paths() {
        let claims = find_claims_in_document(&path, &read_repository_text(&path));
        assert!(
            claims.is_empty(),
            "UNMEASURED CLAIM in {path}: {claims:?}. Delete it from {path}, or replace it with a number that \
             benchmarks/paper-grid.json holds and say which row it comes from. Speed and quality claims \
             must come from the stored file; see docs/adr/0001-benchmark-protocol.md."
        );
    }
}

#[test]
fn crate_description_and_help_text_make_no_unmeasured_claims() {
    let description =
        cargo_description_of(&read_repository_text(CARGO_TOML_PATH)).unwrap_or_else(|| {
            panic!("{CARGO_TOML_PATH} has no description line; the gate would pass on nothing.")
        });
    let mut texts: Vec<(String, String)> =
        vec![(format!("{CARGO_TOML_PATH} description"), description)];
    collect_clap_help_texts(&Cli::command(), &mut texts);
    assert!(
        texts.len() > 2,
        "the clap help texts were not found; the gate would pass on nothing. Check src/presentation/cli.rs."
    );
    for (source, text) in texts {
        let claims = find_unmeasured_claims(&text);
        assert!(
            claims.is_empty(),
            "UNMEASURED CLAIM in the {source}: {claims:?}. Reword it in {CARGO_TOML_PATH} or \
             src/presentation/cli.rs; speed and quality claims must come from benchmarks/paper-grid.json."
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
        "It is 40x-faster than the paper.",
        "the state of the art",
        "a state\nof the\nart engine",
        "runs sub second",
        "runs sub-second",
        "takes <1-second",
        "takes <1 second",
        "a 40 X-speedup",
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
        "a sub-set of the second pass",
    ] {
        assert!(
            find_unmeasured_claims(honest).is_empty(),
            "matcher fired on: {honest}"
        );
    }
}

#[test]
fn claim_matcher_folds_unicode_hyphens_and_ignores_invisible_characters() {
    for claim in [
        "state\u{2011}of\u{2011}the\u{2011}art",
        "It is 40x\u{2011}faster than the paper.",
        "runs sub\u{2013}second",
        "runs sub\u{2010}second and sub\u{2012}second",
        "a 40x\u{2014}faster engine",
        "a 40x\u{2015}faster engine",
        "A SO\u{200B}TA engine.",
        "A SO\u{200C}TA engine.",
        "A SO\u{200D}TA engine.",
        "A SO\u{FEFF}TA engine.",
        "runs sub\u{00AD}second",
    ] {
        assert!(
            !find_unmeasured_claims(claim).is_empty(),
            "matcher missed: {claim:?}"
        );
    }
    assert_eq!(
        find_unmeasured_claims("a sub\u{2016}set of the second pass"),
        Vec::<String>::new()
    );
}

#[test]
fn unclosed_backtick_does_not_exempt_the_rest_of_the_line() {
    let stray_backtick = "The engine is \x60 SOTA and 40x faster.";
    assert!(has_claim_in_document(DRIFT_GATES_ADR_PATH, stray_backtick));
    let stray_after_span = "\x60SOTA\x60 is quoted but a stray \x60 SOTA is not.";
    assert!(has_claim_in_document(
        DRIFT_GATES_ADR_PATH,
        stray_after_span
    ));
    let double_backtick_span = "quoted \x60\x60SOTA \x60 inside\x60\x60 only.";
    assert!(!has_claim_in_document(
        DRIFT_GATES_ADR_PATH,
        double_backtick_span
    ));
    let mismatched_runs = "\x60\x60SOTA\x60 is not a closed span.";
    assert!(has_claim_in_document(DRIFT_GATES_ADR_PATH, mismatched_runs));
}

#[test]
fn code_span_exemption_applies_only_to_the_drift_gates_adr() {
    let quoting_text =
        "The gate bans \x60SOTA\x60 and \x60sub-second\x60 and \x60state-of-the-art\x60.";
    assert!(!has_claim_in_document(DRIFT_GATES_ADR_PATH, quoting_text));
    assert!(has_claim_in_document(README_PATH, quoting_text));
    assert!(has_claim_in_document(
        "docs/adr/0001-benchmark-protocol.md",
        quoting_text
    ));
    let bare_text = "A SOTA engine, \x60SOTA\x60 quoted.";
    assert!(has_claim_in_document(DRIFT_GATES_ADR_PATH, bare_text));
}

#[test]
fn description_reader_reads_the_real_key_and_multi_line_values() {
    let decoy_first =
        "[package]\nname = \"x\"\ndescription_long = \"ok\"\ndescription = \"A SOTA engine\"\n";
    assert_eq!(
        cargo_description_of(decoy_first).as_deref(),
        Some("\"A SOTA engine\"")
    );
    let spaced_key = "[package]\ndescription   =   \"A SOTA engine\"\n";
    assert_eq!(
        cargo_description_of(spaced_key).as_deref(),
        Some("\"A SOTA engine\"")
    );
    let multi_line = "[package]\ndescription = \"\"\"\nplain first line\nA SOTA engine, 40x faster.\n\"\"\"\nversion = \"1\"\n";
    let description = cargo_description_of(multi_line).expect("the multi-line description is read");
    assert!(has_claim_in_document(README_PATH, &description));
    let literal_multi_line = "[package]\ndescription = '''\nA SOTA engine\n'''\n";
    let literal_description = cargo_description_of(literal_multi_line)
        .expect("the literal multi-line description is read");
    assert!(has_claim_in_document(README_PATH, &literal_description));
    let other_table_first =
        "[dependencies]\ndescription = \"decoy\"\n[package]\ndescription = \"real\"\n";
    assert_eq!(
        cargo_description_of(other_table_first).as_deref(),
        Some("\"real\"")
    );
    assert_eq!(cargo_description_of("[package]\nname = \"x\"\n"), None);
}

#[test]
fn description_reader_finds_the_cargo_description() {
    let cargo_text = "[package]\nname = \"x\"\ndescription = \"A SOTA tool\"\n";
    assert_eq!(
        cargo_description_of(cargo_text).as_deref(),
        Some("\"A SOTA tool\"")
    );
    assert!(has_claim_in_document(
        README_PATH,
        &cargo_description_of(cargo_text).unwrap_or_default()
    ));
}

// Gate 5: every file under docs/adr is linked from ARCHITECTURE.md.

fn strip_html_comments(text: &str) -> String {
    let mut visible_text = String::new();
    let mut remaining_text = text;
    while let Some(comment_start) = remaining_text.find(HTML_COMMENT_OPEN) {
        visible_text.push_str(&remaining_text[..comment_start]);
        match remaining_text[comment_start..].find(HTML_COMMENT_CLOSE) {
            Some(comment_length) => {
                remaining_text =
                    &remaining_text[comment_start + comment_length + HTML_COMMENT_CLOSE.len()..];
            }
            None => return visible_text,
        }
    }
    visible_text.push_str(remaining_text);
    visible_text
}

fn links_to_adr(architecture_text: &str, adr_relative_path: &str) -> bool {
    let visible_text = strip_html_comments(&strip_fenced_code(architecture_text));
    let adr_path = Path::new(ADR_DIRECTORY_PATH).join(adr_relative_path);
    extract_relative_link_targets(&visible_text)
        .iter()
        .any(|link_target| {
            resolve_relative_link(ARCHITECTURE_PATH, link_target).as_deref()
                == Some(adr_path.as_path())
        })
}

#[test]
fn every_adr_is_linked_from_architecture() {
    let architecture_text = read_repository_text(ARCHITECTURE_PATH);
    let adr_paths = adr_relative_paths();
    assert!(
        !adr_paths.is_empty(),
        "{ADR_DIRECTORY_PATH} has no ADR files; the gate would pass on nothing."
    );
    for adr_relative_path in adr_paths {
        assert!(
            links_to_adr(&architecture_text, &adr_relative_path),
            "DRIFT: {ADR_DIRECTORY_PATH}/{adr_relative_path} is not linked from {ARCHITECTURE_PATH} as a visible \
             markdown link ]({ADR_DIRECTORY_PATH}/{adr_relative_path}). Add it in the Measurement section of \
             {ARCHITECTURE_PATH}; a link inside an HTML comment does not count."
        );
    }
}

#[test]
fn adr_link_check_ignores_html_comments_and_bare_names() {
    let visible = "see [ADR](docs/adr/0001-a.md) here";
    assert!(links_to_adr(visible, "0001-a.md"));
    let commented = "<!-- [ADR](docs/adr/0001-a.md) -->\nnothing visible";
    assert!(!links_to_adr(commented, "0001-a.md"));
    let multiline_comment = "x <!--\n[ADR](docs/adr/0001-a.md)\n--> y";
    assert!(!links_to_adr(multiline_comment, "0001-a.md"));
    let unterminated_comment = "x <!-- [ADR](docs/adr/0001-a.md)";
    assert!(!links_to_adr(unterminated_comment, "0001-a.md"));
    let bare_mention = "docs/adr/0001-a.md is mentioned (docs/adr/0001-a.md) but not linked";
    assert!(!links_to_adr(bare_mention, "0001-a.md"));
    let nested_link = "[ADR](docs/adr/sub/0002-b.md)";
    assert!(links_to_adr(nested_link, "sub/0002-b.md"));
}

#[test]
fn adr_listing_includes_nested_files_of_any_extension() {
    let scratch_directory =
        std::env::temp_dir().join(format!("bss-docs-drift-listing-{}", std::process::id()));
    std::fs::create_dir_all(scratch_directory.join("nested"))
        .expect("create the scratch directory");
    std::fs::write(scratch_directory.join("0001-a.md"), "a").expect("write a markdown file");
    std::fs::write(scratch_directory.join("notes.txt"), "b").expect("write a text file");
    std::fs::write(scratch_directory.join("nested").join("0002-b.md"), "c")
        .expect("write a nested file");
    let listed_files = list_files_under(&scratch_directory);
    std::fs::remove_dir_all(&scratch_directory).expect("remove the scratch directory");
    assert_eq!(
        listed_files,
        vec!["0001-a.md", "nested/0002-b.md", "notes.txt"]
    );
}

// Gate 6: the CI workflow equals its pinned copy, and the pinned copy keeps every check.

fn normalize_workflow_lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = text
        .lines()
        .map(|line| line.trim_end().to_string())
        .collect();
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

/// The first line where the two texts differ, as (1-based line number, actual line, pinned line).
fn first_differing_line(actual_text: &str, pinned_text: &str) -> Option<(usize, String, String)> {
    let actual_lines = normalize_workflow_lines(actual_text);
    let pinned_lines = normalize_workflow_lines(pinned_text);
    (0..actual_lines.len().max(pinned_lines.len())).find_map(|index| {
        let actual_line = actual_lines
            .get(index)
            .map_or(END_OF_FILE_PLACEHOLDER, String::as_str);
        let pinned_line = pinned_lines
            .get(index)
            .map_or(END_OF_FILE_PLACEHOLDER, String::as_str);
        (actual_line != pinned_line)
            .then(|| (index + 1, actual_line.to_string(), pinned_line.to_string()))
    })
}

fn indentation_of(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

fn active_lines_of(lines: &[String]) -> Vec<&String> {
    lines
        .iter()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .collect()
}

/// The trimmed lines nested under a header line, or None when the header is absent.
fn child_lines_of(
    lines: &[String],
    header_line: &str,
    header_indent: usize,
) -> Option<Vec<String>> {
    let header_at = lines
        .iter()
        .position(|line| indentation_of(line) == header_indent && line.trim() == header_line)?;
    Some(
        active_lines_of(&lines[header_at + 1..])
            .into_iter()
            .take_while(|line| indentation_of(line) > header_indent)
            .map(|line| line.trim().to_string())
            .collect(),
    )
}

fn run_value_of(trimmed_line: &str) -> Option<&str> {
    trimmed_line
        .strip_prefix("- run:")
        .or_else(|| trimmed_line.strip_prefix("run:"))
        .map(str::trim)
}

/// Shape rules for every active line: no quoted key, no space before a colon, no block scalar
/// and only the allowed actions, because the token scan reads text and quoting or escapes hide it.
fn ci_line_shape_violations(active_lines: &[&String]) -> Vec<String> {
    let mut violations: Vec<String> = Vec::new();
    for line in active_lines {
        let trimmed_line = line.trim();
        let entry = trimmed_line.strip_prefix("- ").unwrap_or(trimmed_line);
        let Some((key_text, value_text)) = entry.split_once(':') else {
            continue;
        };
        let value = value_text.trim();
        if key_text.contains(['"', '\'']) {
            violations.push(format!("quoted key is not allowed: {trimmed_line:?}"));
        }
        if key_text.ends_with(char::is_whitespace) {
            violations.push(format!(
                "space before a colon is not allowed: {trimmed_line:?}"
            ));
        }
        if value.starts_with(['|', '>']) {
            violations.push(format!("block scalar is not allowed: {trimmed_line:?}"));
        }
        if key_text.trim() == "uses" && !CI_ALLOWED_ACTIONS.contains(&value) {
            violations.push(format!("action is not in the allowed list: {value:?}"));
        }
    }
    violations
}

fn workflow_trigger_violations(lines: &[String]) -> Vec<String> {
    let mut violations: Vec<String> = Vec::new();
    if child_lines_of(lines, "pull_request:", CI_JOB_INDENT_FOR_TRIGGERS) != Some(Vec::new()) {
        violations.push("pull_request must be a bare trigger without keys".to_string());
    }
    if child_lines_of(lines, "push:", CI_JOB_INDENT_FOR_TRIGGERS)
        != Some(vec![CI_PUSH_BRANCHES_LINE.to_string()])
    {
        violations.push(format!(
            "push must be limited to exactly {CI_PUSH_BRANCHES_LINE}"
        ));
    }
    if child_lines_of(lines, "permissions:", 0) != Some(vec![CI_PERMISSIONS_LINE.to_string()]) {
        violations.push(format!("permissions must be exactly {CI_PERMISSIONS_LINE}"));
    }
    violations
}

/// Everything the pinned workflow must keep, so that a pin updated carelessly still fails here.
fn ci_policy_violations(workflow_text: &str) -> Vec<String> {
    let lines = normalize_workflow_lines(workflow_text);
    let active_lines = active_lines_of(&lines);
    let mut violations = workflow_trigger_violations(&lines);
    violations.extend(ci_line_shape_violations(&active_lines));
    if !active_lines
        .iter()
        .any(|line| line.trim() == CI_JOB_NAME_LINE)
    {
        violations.push(format!("job name line {CI_JOB_NAME_LINE:?} is missing"));
    }
    let mut run_commands: Vec<String> = Vec::new();
    for line in &active_lines {
        let Some(run_value) = run_value_of(line.trim()) else {
            continue;
        };
        if run_value.is_empty() || run_value.starts_with('|') || run_value.starts_with('>') {
            violations.push(format!(
                "block-scalar run is not allowed: {:?}",
                line.trim()
            ));
        }
        run_commands.push(run_value.to_string());
    }
    if run_commands != CI_EXPECTED_RUN_COMMANDS {
        violations.push(format!(
            "run commands are {run_commands:?}, expected exactly {CI_EXPECTED_RUN_COMMANDS:?}"
        ));
    }
    for token in CI_FORBIDDEN_TOKENS {
        if active_lines.iter().any(|line| line.contains(token)) {
            violations.push(format!("forbidden token {token:?} is present"));
        }
    }
    violations
}

#[test]
fn ci_workflow_equals_its_pinned_copy() {
    let workflow_text = read_repository_text(CI_WORKFLOW_PATH);
    if let Some((line_number, actual_line, pinned_line)) =
        first_differing_line(&workflow_text, PINNED_CI_WORKFLOW)
    {
        panic!(
            "GATE WEAKENED: {CI_WORKFLOW_PATH} differs from its pinned copy at line {line_number}.\n\
             workflow: {actual_line:?}\npinned:   {pinned_line:?}\n{CI_PIN_UPDATE_INSTRUCTION}."
        );
    }
}

#[test]
fn pinned_ci_workflow_keeps_every_check_strict() {
    let violations = ci_policy_violations(PINNED_CI_WORKFLOW);
    assert!(
        violations.is_empty(),
        "GATE WEAKENED: the pinned workflow in tests/docs_drift.rs breaks the policy: {violations:?}. \
         Restore the check; the master ruleset requires the job named in {CI_JOB_NAME_LINE:?}."
    );
}

fn pinned_workflow_with(replaced_text: &str, replacement_text: &str) -> String {
    assert_eq!(
        PINNED_CI_WORKFLOW.matches(replaced_text).count(),
        1,
        "the regression input must anchor on text that occurs once in the pinned workflow: {replaced_text:?}"
    );
    PINNED_CI_WORKFLOW.replacen(replaced_text, replacement_text, 1)
}

#[test]
fn ci_policy_rejects_every_known_way_to_weaken_the_workflow() {
    let test_step_name = "      - name: Cargo Test\n";
    let bypass_inputs: [(&str, String); 20] = [
        ("|| true suffix", pinned_workflow_with("run: cargo test --verbose", "run: cargo test --verbose || true")),
        ("skip flag", pinned_workflow_with("run: cargo test --verbose", "run: cargo test --verbose -- --skip docs_drift")),
        ("--no-run", pinned_workflow_with("run: cargo test --verbose", "run: cargo test --verbose --no-run")),
        ("clippy allow", pinned_workflow_with("run: cargo clippy -- -D warnings", "run: cargo clippy -- -D warnings -A clippy::pedantic")),
        ("step if: false", pinned_workflow_with(test_step_name, &format!("{test_step_name}        if: false\n"))),
        ("job-level if", pinned_workflow_with("    runs-on: ubuntu-latest\n", "    runs-on: ubuntu-latest\n    if: false\n")),
        ("custom shell", pinned_workflow_with("run: cargo test --verbose", "run: cargo test --verbose\n        shell: bash -c 'exit 0' {0}")),
        ("RUSTFLAGS env", pinned_workflow_with("  CARGO_TERM_COLOR: always", "  CARGO_TERM_COLOR: always\n  RUSTFLAGS: --cap-lints allow")),
        ("block-scalar decoy", pinned_workflow_with("run: cargo test --verbose", "run: |\n          run: cargo test --verbose")),
        ("removed pull_request trigger", pinned_workflow_with("  pull_request:\n", "")),
        ("pull_request branches filter", pinned_workflow_with("  pull_request:\n", "  pull_request:\n    branches: [ nowhere ]\n")),
        ("paths-ignore", pinned_workflow_with("  pull_request:\n", "  pull_request:\n    paths-ignore: [ '**' ]\n")),
        ("widened push", pinned_workflow_with("branches: [ master ]", "branches: [ '**' ]")),
        ("write permissions", pinned_workflow_with("contents: read", "contents: write")),
        ("removed cargo check", pinned_workflow_with("      - name: Cargo Check\n        run: cargo check --verbose\n\n", "")),
        ("removed release build", pinned_workflow_with("\n\n      - name: Release Build Verification\n        run: cargo build --release --verbose", "")),
        ("needs decoy", pinned_workflow_with("    runs-on: ubuntu-latest\n", "    runs-on: ubuntu-latest\n    needs: other\n")),
        ("continue-on-error", pinned_workflow_with(test_step_name, &format!("{test_step_name}        continue-on-error: true\n"))),
        ("renamed job", pinned_workflow_with("name: Build, Test & Lint", "name: Quick check")),
        ("quoted job name", pinned_workflow_with("name: Build, Test & Lint", "name: \"Build, Test & Lint\"")),
    ];
    for (label, workflow_text) in &bypass_inputs {
        assert!(
            !ci_policy_violations(workflow_text).is_empty(),
            "the policy missed this bypass: {label}"
        );
    }
}

fn assert_policy_rejects_every_input(inputs: &[(&str, String)]) {
    for (label, workflow_text) in inputs {
        assert!(
            !ci_policy_violations(workflow_text).is_empty(),
            "the policy missed this bypass: {label}"
        );
    }
}

#[test]
fn ci_policy_rejects_actions_outside_the_allowed_list() {
    assert_policy_rejects_every_input(&[
        (
            "local composite action",
            pinned_workflow_with("uses: actions/checkout@v4", "uses: ./.github/actions/setup"),
        ),
        (
            "third-party swap",
            pinned_workflow_with(
                "uses: Swatinem/rust-cache@v2",
                "uses: evil-org/rust-cache@v2",
            ),
        ),
        (
            "other version tag",
            pinned_workflow_with("uses: actions/checkout@v4", "uses: actions/checkout@v3"),
        ),
        (
            "quoted action",
            pinned_workflow_with("uses: actions/checkout@v4", "uses: \"actions/checkout@v4\""),
        ),
        (
            "added action",
            pinned_workflow_with(
                "      - name: Cargo Fmt\n",
                "      - uses: actions/setup-node@v4\n      - name: Cargo Fmt\n",
            ),
        ),
    ]);
}

#[test]
fn ci_policy_rejects_container_services_defaults_working_directory_and_env_hooks() {
    let test_step_name = "      - name: Cargo Test\n";
    assert_policy_rejects_every_input(&[
        (
            "job container",
            pinned_workflow_with(
                "    runs-on: ubuntu-latest\n",
                "    runs-on: ubuntu-latest\n    container: attacker/fake-cargo:latest\n",
            ),
        ),
        (
            "job services",
            pinned_workflow_with(
                "    runs-on: ubuntu-latest\n",
                "    runs-on: ubuntu-latest\n    services:\n      stub:\n        image: x\n",
            ),
        ),
        (
            "workflow defaults",
            pinned_workflow_with("jobs:\n", "defaults:\n  run:\n    shell: bash\njobs:\n"),
        ),
        (
            "step working-directory",
            pinned_workflow_with(
                test_step_name,
                &format!("{test_step_name}        working-directory: .github/stub\n"),
            ),
        ),
        (
            "BASH_ENV",
            pinned_workflow_with(
                "  CARGO_TERM_COLOR: always",
                "  CARGO_TERM_COLOR: always\n  BASH_ENV: .github/hook.sh",
            ),
        ),
        (
            "GITHUB_ENV",
            pinned_workflow_with(
                "  CARGO_TERM_COLOR: always",
                "  CARGO_TERM_COLOR: always\n  GITHUB_ENV: .github/file",
            ),
        ),
    ]);
}

#[test]
fn ci_policy_rejects_quoted_keys_spaced_colons_and_block_scalars() {
    let test_step_name = "      - name: Cargo Test\n";
    assert_policy_rejects_every_input(&[
        (
            "quoted shell key",
            pinned_workflow_with(
                test_step_name,
                &format!("{test_step_name}        \"shell\": true {{0}}\n"),
            ),
        ),
        (
            "quoted if key",
            pinned_workflow_with(
                test_step_name,
                &format!("{test_step_name}        \"if\": false\n"),
            ),
        ),
        (
            "single-quoted key",
            pinned_workflow_with(
                test_step_name,
                &format!("{test_step_name}        'if': false\n"),
            ),
        ),
        (
            "escaped key",
            pinned_workflow_with(
                test_step_name,
                &format!("{test_step_name}        \"continue\\x2Don-error\": true\n"),
            ),
        ),
        (
            "escaped env key",
            pinned_workflow_with(
                "  CARGO_TERM_COLOR: always",
                "  CARGO_TERM_COLOR: always\n  \"RUST\\x46LAGS\": x",
            ),
        ),
        (
            "space before colon",
            pinned_workflow_with(
                test_step_name,
                &format!("{test_step_name}        run : echo decoy\n"),
            ),
        ),
        (
            "block scalar outside run",
            pinned_workflow_with("name: CI\n", "name: CI\nrun-name: |\n  pull_request:\n"),
        ),
        (
            "folded scalar",
            pinned_workflow_with("name: CI\n", "name: CI\nrun-name: >-\n  decoy\n"),
        ),
        (
            "quoted job name",
            pinned_workflow_with("name: Build, Test & Lint", "name: \"Build, Test & Lint\""),
        ),
    ]);
}

#[test]
fn pin_comparison_names_the_first_differing_line_and_ignores_only_whitespace_noise() {
    assert_eq!(
        first_differing_line(PINNED_CI_WORKFLOW, PINNED_CI_WORKFLOW),
        None
    );
    let with_windows_line_endings = PINNED_CI_WORKFLOW.replace('\n', "\r\n");
    assert_eq!(
        first_differing_line(&with_windows_line_endings, PINNED_CI_WORKFLOW),
        None
    );
    let with_trailing_noise = format!("{}\n\n", PINNED_CI_WORKFLOW.replace('\n', "  \n"));
    assert_eq!(
        first_differing_line(&with_trailing_noise, PINNED_CI_WORKFLOW),
        None
    );

    let quoted_name =
        pinned_workflow_with("name: Build, Test & Lint", "name: \"Build, Test & Lint\"");
    let name_line_number = PINNED_CI_WORKFLOW
        .lines()
        .position(|line| line.trim() == CI_JOB_NAME_LINE)
        .expect("the pinned workflow names its job")
        + 1;
    let (line_number, actual_line, pinned_line) =
        first_differing_line(&quoted_name, PINNED_CI_WORKFLOW).expect("a quoted name is an edit");
    assert_eq!(line_number, name_line_number);
    assert!(actual_line.contains('"') && !pinned_line.contains('"'));

    let dash_run_form = pinned_workflow_with(
        "        run: cargo fmt --check",
        "      - run: cargo fmt --check",
    );
    assert!(first_differing_line(&dash_run_form, PINNED_CI_WORKFLOW).is_some());
    let truncated = pinned_workflow_with("\n\n      - name: Release Build Verification\n        run: cargo build --release --verbose", "");
    let (_, truncated_actual, _) =
        first_differing_line(&truncated, PINNED_CI_WORKFLOW).expect("a removed step is an edit");
    assert_eq!(truncated_actual, END_OF_FILE_PLACEHOLDER);
}

// Gate 7: every relative markdown link in a shipped document points at an existing file.

/// The destination of an inline link: angle brackets allow spaces, otherwise it ends at a space or ")".
fn inline_link_destination(text_after_opening: &str) -> Option<&str> {
    if let Some(angle_destination) = text_after_opening.strip_prefix('<') {
        return angle_destination
            .split_once('>')
            .map(|(destination, _)| destination);
    }
    let destination_end =
        text_after_opening.find(|character: char| character == ')' || character.is_whitespace())?;
    Some(&text_after_opening[..destination_end])
}

/// The destination of a reference definition line such as "[label]: path".
fn reference_definition_destination(line: &str) -> Option<&str> {
    let after_bracket = line.trim_start().strip_prefix('[')?;
    let (label, after_label) = after_bracket.split_once(REFERENCE_DEFINITION_SEPARATOR)?;
    if label.is_empty() || label.starts_with(FOOTNOTE_LABEL_PREFIX) {
        return None;
    }
    let destination_text = after_label.trim_start();
    if let Some(angle_destination) = destination_text.strip_prefix('<') {
        return angle_destination
            .split_once('>')
            .map(|(destination, _)| destination);
    }
    destination_text.split_whitespace().next()
}

fn relative_path_of_link_destination(destination: &str) -> Option<String> {
    let path_without_suffix = destination
        .split(LINK_SUFFIX_SEPARATORS)
        .next()
        .unwrap_or_default();
    let is_external = path_without_suffix.contains(EXTERNAL_LINK_SCHEME_MARKER)
        || path_without_suffix.starts_with(MAILTO_PREFIX)
        || path_without_suffix.starts_with(PROTOCOL_RELATIVE_PREFIX);
    (!path_without_suffix.is_empty() && !is_external).then(|| path_without_suffix.to_string())
}

/// Inline links and reference definitions outside fenced code, without anchor or query.
fn extract_relative_link_targets(markdown_text: &str) -> Vec<String> {
    let visible_text = strip_fenced_code(markdown_text);
    let inline_destinations = visible_text
        .match_indices("](")
        .filter_map(|(link_start, _)| inline_link_destination(&visible_text[link_start + 2..]));
    let definition_destinations = visible_text
        .lines()
        .filter_map(reference_definition_destination);
    inline_destinations
        .chain(definition_destinations)
        .filter_map(relative_path_of_link_destination)
        .collect()
}

/// The repository-relative path a link points at, or None when it climbs above the repository root.
fn resolve_relative_link(linking_file_path: &str, link_target: &str) -> Option<PathBuf> {
    let unrooted_path = match link_target.strip_prefix(ROOT_RELATIVE_PREFIX) {
        Some(root_relative_path) => PathBuf::from(root_relative_path),
        None => Path::new(linking_file_path)
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .join(link_target),
    };
    let mut resolved_path = PathBuf::new();
    for component in unrooted_path.components() {
        match component {
            Component::ParentDir => {
                if !resolved_path.pop() {
                    return None;
                }
            }
            Component::CurDir => {}
            other_component => resolved_path.push(other_component.as_os_str()),
        }
    }
    Some(resolved_path)
}

#[test]
fn every_relative_markdown_link_resolves_to_an_existing_file() {
    for document_path in shipped_markdown_paths() {
        for link_target in extract_relative_link_targets(&read_repository_text(&document_path)) {
            let resolved_path = resolve_relative_link(&document_path, &link_target)
                .unwrap_or_else(|| {
                    panic!(
                        "LINK ABOVE ROOT: {document_path} links to {link_target:?}, which climbs above the repository root. \
                         Fix the link."
                    )
                });
            assert!(
                repository_file(&resolved_path.to_string_lossy()).exists(),
                "BROKEN LINK: {document_path} links to {link_target:?}, which resolves to {} and does not exist. \
                 Fix the link or restore the file.",
                resolved_path.display()
            );
        }
    }
}

#[test]
fn link_extraction_skips_external_and_anchor_only_links_and_strips_anchors() {
    let markdown = "[a](docs/a.md) [b](https://example.org/x) [c](mailto:x@y.z) [d](#section) \
                    [e](docs/e.md#part) ![f](img/f.png \"title\") [g](http://h.i)";
    assert_eq!(
        extract_relative_link_targets(markdown),
        vec!["docs/a.md", "docs/e.md", "img/f.png"]
    );
}

#[test]
fn link_extraction_reads_reference_style_definitions() {
    let markdown = "see [x][r]\n\n[r]: docs/nope.md\n  [s]: <docs/with space.md> \"Title\"\n\
                    [t]: https://example.org/x\n[^note]: not a link\n[u]: docs/u.md#part\n";
    assert_eq!(
        extract_relative_link_targets(markdown),
        vec!["docs/nope.md", "docs/with space.md", "docs/u.md"]
    );
}

#[test]
fn link_extraction_ignores_fenced_code_and_accepts_angle_query_and_root_links() {
    let fence = "\x60\x60\x60";
    let markdown = format!(
        "{fence}rust\nhandlers[0](context);\n[r]: docs/in-fence.md\n{fence}\n\
         ~~~\n[a](docs/in-tilde-fence.md)\n~~~\n\
         [b](<docs/with space.md>) [c](docs/c.md?plain=1) [d](/docs/d.md) [e](docs/e.md?x=1#y)\n"
    );
    assert_eq!(
        extract_relative_link_targets(&markdown),
        vec!["docs/with space.md", "docs/c.md", "/docs/d.md", "docs/e.md"]
    );
}

#[test]
fn link_resolution_is_relative_to_the_linking_file_and_flags_missing_targets() {
    assert_eq!(
        resolve_relative_link(
            PULL_REQUEST_TEMPLATE_PATH,
            "../docs/adr/0001-benchmark-protocol.md"
        ),
        Some(PathBuf::from("docs/adr/0001-benchmark-protocol.md"))
    );
    assert_eq!(
        resolve_relative_link(README_PATH, "./LICENSE"),
        Some(PathBuf::from("LICENSE"))
    );
    assert!(repository_file("LICENSE").exists());
    let broken_target = resolve_relative_link(README_PATH, "docs/adr/no-such-adr.md")
        .expect("a path inside the repository resolves");
    assert!(!repository_file(&broken_target.to_string_lossy()).exists());
    let escaping_target = resolve_relative_link(
        PULL_REQUEST_TEMPLATE_PATH,
        "docs/adr/0001-benchmark-protocol.md",
    )
    .expect("a path inside the repository resolves");
    assert!(!repository_file(&escaping_target.to_string_lossy()).exists());
}

#[test]
fn link_resolution_rejects_paths_above_the_root_and_reads_root_relative_links() {
    assert_eq!(resolve_relative_link(README_PATH, "../README.md"), None);
    assert_eq!(
        resolve_relative_link(PULL_REQUEST_TEMPLATE_PATH, "../../README.md"),
        None
    );
    assert_eq!(resolve_relative_link(README_PATH, "/../README.md"), None);
    assert_eq!(
        resolve_relative_link(
            PULL_REQUEST_TEMPLATE_PATH,
            "/docs/adr/0001-benchmark-protocol.md"
        ),
        Some(PathBuf::from("docs/adr/0001-benchmark-protocol.md"))
    );
}

#[test]
fn adr_link_check_accepts_anchor_title_dot_slash_and_angle_links_but_not_fenced_ones() {
    for accepted_link in [
        "[ADR](docs/adr/0004-new.md#context)",
        "[ADR](docs/adr/0004-new.md \"Title\")",
        "[ADR](./docs/adr/0004-new.md)",
        "[ADR](<docs/adr/0004-new.md>)",
        "[ADR](/docs/adr/0004-new.md)",
        "[ADR](docs/adr/0004-new.md?plain=1)",
        "[ADR][r]\n\n[r]: docs/adr/0004-new.md",
    ] {
        assert!(
            links_to_adr(accepted_link, "0004-new.md"),
            "not accepted: {accepted_link}"
        );
    }
    let fence = "\x60\x60\x60";
    let fenced_link = format!("{fence}text\n[ADR](docs/adr/0004-new.md)\n{fence}\nnothing visible");
    assert!(!links_to_adr(&fenced_link, "0004-new.md"));
    let tilde_fenced_link = "~~~\n[ADR](docs/adr/0004-new.md)\n~~~\n";
    assert!(!links_to_adr(tilde_fenced_link, "0004-new.md"));
    assert!(!links_to_adr(
        "[ADR](docs/adr/0004-other.md)",
        "0004-new.md"
    ));
}

#[test]
fn lint_block_extraction_reads_fence_variants_in_any_letter_case() {
    let block = "[lints.rust]\nunsafe_code = \"allow\"\n";
    let expected = vec![vec![
        "[lints.rust]".to_string(),
        "unsafe_code = \"allow\"".to_string(),
    ]];
    for (label, opening, closing) in [
        ("upper-case info string", "\x60\x60\x60TOML", "\x60\x60\x60"),
        ("mixed-case info string", "\x60\x60\x60Toml", "\x60\x60\x60"),
        ("four backticks", "\x60\x60\x60\x60toml", "\x60\x60\x60\x60"),
        (
            "longer closing fence",
            "\x60\x60\x60toml",
            "\x60\x60\x60\x60\x60",
        ),
        ("tilde fence", "~~~toml", "~~~"),
        (
            "extra info words",
            "\x60\x60\x60toml title=\"x\"",
            "\x60\x60\x60",
        ),
    ] {
        let document = format!("{opening}\n{block}{closing}\n");
        assert_eq!(
            extract_lint_blocks(&document),
            expected,
            "not read: {label}"
        );
    }
    let ini_block = format!("\x60\x60\x60ini\n{block}\x60\x60\x60\n");
    assert_eq!(extract_lint_blocks(&ini_block), Vec::<Vec<String>>::new());
    let shorter_inner_fence =
        "\x60\x60\x60\x60toml\n[lints.rust]\n\x60\x60\x60\nunsafe_code = \"allow\"\n\x60\x60\x60\x60\n";
    assert_eq!(
        extract_lint_blocks(shorter_inner_fence),
        vec![vec![
            "[lints.rust]".to_string(),
            "\x60\x60\x60".to_string(),
            "unsafe_code = \"allow\"".to_string(),
        ]]
    );
}
