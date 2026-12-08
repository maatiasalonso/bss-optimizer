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
const CI_WORKFLOW_DIRECTORY_PATH: &str = ".github/workflows";
const CI_WORKFLOW_FILE_NAME: &str = "ci.yml";
const CI_WORKFLOW_PATH: &str = ".github/workflows/ci.yml";
const LOCAL_ACTIONS_DIRECTORY_PATH: &str = ".github/actions";

const LINTS_TABLE_NAME: &str = "lints";
const TOML_INFO_STRING: &str = "toml";
const INFO_STRING_COMMA: char = ',';
const TILDE_FENCE_CHARACTER: char = '~';
const MINIMUM_FENCE_LENGTH: usize = 3;
const REFERENCE_DEFINITION_SEPARATOR: &str = "]:";
const FOOTNOTE_LABEL_PREFIX: char = '^';
const LINK_SUFFIX_SEPARATORS: [char; 2] = ['#', '?'];
const ROOT_RELATIVE_PREFIX: char = '/';
const PROTOCOL_RELATIVE_PREFIX: &str = "//";
const FENCE_MARKER: &str = "\x60\x60\x60";
const CODE_SPAN_DELIMITER: char = '\x60';
const README_START_MARKER: &str = "<!-- paper-grid:start -->";
const README_END_MARKER: &str = "<!-- paper-grid:end -->";
const HTML_COMMENT_OPEN: &str = "<!--";
const HTML_COMMENT_CLOSE: &str = "-->";
const BLOCK_QUOTE_MARKER: char = '>';
const LIST_BULLET_CHARACTERS: [char; 3] = ['-', '*', '+'];
const ORDERED_LIST_DELIMITERS: [char; 2] = ['.', ')'];
const MAXIMUM_ORDERED_LIST_DIGITS: usize = 9;
const HTML_LINK_ATTRIBUTE_NAMES: [&str; 2] = ["href", "src"];
const HTML_ATTRIBUTE_ASSIGNMENT: char = '=';
const HTML_ENTITY_START: char = '&';
const HTML_ENTITY_END: char = ';';
const HTML_NUMERIC_ENTITY_PREFIX: char = '#';
const HTML_HEXADECIMAL_ENTITY_PREFIXES: [char; 2] = ['x', 'X'];
const MAXIMUM_HTML_ENTITY_NAME_LENGTH: usize = 32;

// The non-ASCII characters the checked documents use today. Anything else, invisible or
// look-alike, fails gate 4 instead of being folded or removed by the claim matcher.
const ALLOWED_NON_ASCII_CHARACTERS: [char; 19] = [
    '\u{2014}', // em dash
    '\u{2013}', // en dash
    '\u{2022}', // bullet
    '\u{00A9}', // copyright sign
    '\u{00C1}', // A with acute
    '\u{00E1}', // a with acute
    '\u{00ED}', // i with acute
    '\u{00E9}', // e with acute
    '\u{274C}', // cross mark
    '\u{25BC}', // black down-pointing triangle
    '\u{25BA}', // black right-pointing pointer
    '\u{25B2}', // black up-pointing triangle
    '\u{2500}', // box drawing: horizontal
    '\u{2502}', // box drawing: vertical
    '\u{250C}', // box drawing: down and right
    '\u{2510}', // box drawing: down and left
    '\u{2514}', // box drawing: up and right
    '\u{2518}', // box drawing: up and left
    '\u{252C}', // box drawing: down and horizontal
];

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
const MULTIPLIER_SIGN: char = 'x';
const MULTIPLIER_PLUS_SUFFIX: char = '+';
const PLURAL_SUFFIX: char = 's';
const EMPHASIS_ASTERISK: char = '*';
// Dashes and underscores separate words in a claim, so each one reads as a space.
const CLAIM_SEPARATOR_CHARACTERS: [char; 4] = ['-', '_', '\u{2013}', '\u{2014}'];
const EXTERNAL_LINK_SCHEME_MARKER: &str = "://";
const MAILTO_PREFIX: &str = "mailto:";
const CRATE_DESCRIPTION: &str = env!("CARGO_PKG_DESCRIPTION");

fn repository_file(relative_path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative_path)
}

fn read_repository_text(relative_path: &str) -> String {
    std::fs::read_to_string(repository_file(relative_path))
        .unwrap_or_else(|error| panic!("cannot read {relative_path}: {error}"))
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

/// The documents the repository ships: the root documents and every file under docs/adr,
/// whatever its extension, so a renamed ADR is still read by every gate.
fn shipped_document_paths_with(adr_relative_paths: &[String]) -> Vec<String> {
    let mut document_paths: Vec<String> = SHIPPED_ROOT_DOCUMENT_PATHS
        .iter()
        .map(|path| (*path).to_string())
        .collect();
    document_paths.extend(
        adr_relative_paths
            .iter()
            .map(|relative_path| format!("{ADR_DIRECTORY_PATH}/{relative_path}")),
    );
    document_paths
}

fn shipped_document_paths() -> Vec<String> {
    shipped_document_paths_with(&adr_relative_paths())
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

/// A table header whose name is lints or starts with lints., spaces inside the brackets included.
fn is_lints_table_header(line: &str) -> bool {
    line.trim()
        .strip_prefix('[')
        .is_some_and(|after_bracket| after_bracket.trim_start().starts_with(LINTS_TABLE_NAME))
}

fn extract_cargo_lint_lines(cargo_text: &str) -> Vec<String> {
    let mut collected_lines: Vec<String> = Vec::new();
    let mut is_inside_lint_tables = false;
    for line in cargo_text.lines().map(str::trim) {
        if line.starts_with('[') {
            is_inside_lint_tables = is_lints_table_header(line);
        }
        if is_inside_lint_tables && !line.is_empty() {
            collected_lines.push(line.to_string());
        }
    }
    collected_lines
}

fn push_block_if_it_holds_lints(blocks: &mut Vec<Vec<String>>, block_lines: &[&str]) {
    let has_lints_table = block_lines.iter().any(|line| is_lints_table_header(line));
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

/// The first word of the info string, split at spaces and commas: toml,ignore is a toml block.
fn is_toml_fence(fence: &FenceLine<'_>) -> bool {
    fence
        .info_string
        .split(|character: char| character.is_whitespace() || character == INFO_STRING_COMMA)
        .find(|word| !word.is_empty())
        .is_some_and(|first_word| first_word.eq_ignore_ascii_case(TOML_INFO_STRING))
}

/// Every fenced toml block that holds a lints table, indented fences included. The info string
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

/// The lines outside fenced code with their 1-based line numbers, so a link or a link-shaped
/// call shown as code is not read. An unclosed fence runs to the end of the text, as in `CommonMark`.
fn unfenced_lines(markdown_text: &str) -> Vec<(usize, &str)> {
    let mut open_fence: Option<FenceLine<'_>> = None;
    let mut visible_lines: Vec<(usize, &str)> = Vec::new();
    for (line_index, line) in markdown_text.lines().enumerate() {
        match open_fence.as_ref().map(|fence| closes_fence(line, fence)) {
            None => {
                open_fence = parse_fence_line(line);
                if open_fence.is_none() {
                    visible_lines.push((line_index + 1, line));
                }
            }
            Some(true) => open_fence = None,
            Some(false) => {}
        }
    }
    visible_lines
}

fn strip_fenced_code(markdown_text: &str) -> String {
    unfenced_lines(markdown_text)
        .into_iter()
        .map(|(_, line)| line)
        .collect::<Vec<&str>>()
        .join("\n")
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
    for document_path in shipped_document_paths() {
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

#[test]
fn lint_block_extraction_reads_spaced_headers_and_comma_info_strings() {
    let spaced_header = "\x60\x60\x60toml\n[ lints.rust ]\nunsafe_code = \"allow\"\n\x60\x60\x60\n";
    assert_eq!(
        extract_lint_blocks(spaced_header),
        vec![vec![
            "[ lints.rust ]".to_string(),
            "unsafe_code = \"allow\"".to_string(),
        ]]
    );
    let block = "[lints.rust]\nunsafe_code = \"allow\"\n";
    for read_info_string in ["toml,ignore", "TOML,ignore", "toml ,ignore", "toml\tignore"] {
        let document = format!("\x60\x60\x60{read_info_string}\n{block}\x60\x60\x60\n");
        assert_eq!(
            extract_lint_blocks(&document).len(),
            1,
            "not read: {read_info_string}"
        );
    }
    for unread_info_string in ["ini,toml", "tomlx", "text toml"] {
        let document = format!("\x60\x60\x60{unread_info_string}\n{block}\x60\x60\x60\n");
        assert!(
            extract_lint_blocks(&document).is_empty(),
            "read although its first word is not toml: {unread_info_string}"
        );
    }
}

#[test]
fn a_closing_fence_has_no_info_string_and_uses_the_opening_character() {
    let backtick_opening = parse_fence_line("\x60\x60\x60toml").expect("a backtick fence opens");
    assert!(closes_fence("\x60\x60\x60", &backtick_opening));
    assert!(!closes_fence("\x60\x60\x60text", &backtick_opening));
    assert!(!closes_fence("~~~", &backtick_opening));
    let tilde_opening = parse_fence_line("~~~").expect("a tilde fence opens");
    assert!(closes_fence("~~~~", &tilde_opening));
    assert!(!closes_fence("~~", &tilde_opening));
    assert!(!closes_fence("\x60\x60\x60", &tilde_opening));
}

#[test]
fn a_backtick_fence_cannot_carry_a_backtick_in_its_info_string() {
    assert_eq!(
        parse_fence_line("\x60\x60\x60x\x60\x60\x60 [dead](docs/nope.md)"),
        None
    );
    assert!(parse_fence_line("~~~ a\x60b").is_some());
    assert!(parse_fence_line("\x60\x60\x60a b").is_some());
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

// Gate 4: unmeasured claims and unreadable characters are banned from the prose, the crate description
// and the help text.

fn is_word_character(character: char) -> bool {
    character.is_alphanumeric()
}

fn starts_with_word_character(text: &str) -> bool {
    text.chars().next().is_some_and(is_word_character)
}

/// A banned word counts when no word character touches it, except one plural s: "SOTAs" is a claim.
fn contains_banned_word(normalized_text: &str, banned_word: &str) -> bool {
    normalized_text
        .match_indices(banned_word)
        .any(|(start, _)| {
            let before = normalized_text[..start].chars().next_back();
            let after_text = &normalized_text[start + banned_word.len()..];
            let starts_on_word_boundary = !before.is_some_and(is_word_character);
            let ends_on_word_boundary = !starts_with_word_character(after_text)
                || after_text
                    .strip_prefix(PLURAL_SUFFIX)
                    .is_some_and(|after_plural| !starts_with_word_character(after_plural));
            starts_on_word_boundary && ends_on_word_boundary
        })
}

/// Matches "40x faster", "3.5 x speedup", "40x+ faster": a number, an x, an optional plus sign,
/// then a comparison word.
fn contains_multiplier_claim(normalized_text: &str) -> bool {
    let characters: Vec<char> = normalized_text.chars().collect();
    (0..characters.len()).any(|position| {
        if characters[position] != MULTIPLIER_SIGN {
            return false;
        }
        let mut before = position;
        while before > 0 && characters[before - 1] == ' ' {
            before -= 1;
        }
        let follows_number = before > 0 && characters[before - 1].is_ascii_digit();
        if !follows_number {
            return false;
        }
        let after_text: String = characters[position + 1..].iter().collect();
        let after_plus = after_text
            .strip_prefix(MULTIPLIER_PLUS_SUFFIX)
            .unwrap_or(&after_text);
        let trimmed_after = after_plus.trim_start();
        MULTIPLIER_CLAIM_WORDS
            .iter()
            .any(|claim_word| trimmed_after.starts_with(claim_word))
    })
}

/// Lowercase, hyphens, underscores, en and em dashes as spaces, emphasis asterisks removed,
/// whitespace runs collapsed: "40x-faster", "State-of-the-Art", "state of the **art**" and a phrase
/// wrapped over two lines match the same way as the plain spelling. Every other non-ASCII
/// character never gets here: gate 4 rejects it before matching.
fn normalize_for_claim_matching(text: &str) -> String {
    text.chars()
        .filter(|character| *character != EMPHASIS_ASTERISK)
        .map(|character| {
            if CLAIM_SEPARATOR_CHARACTERS.contains(&character) {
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

fn is_allowed_character(character: char) -> bool {
    character.is_ascii() || ALLOWED_NON_ASCII_CHARACTERS.contains(&character)
}

fn is_html_entity_name(entity_name: &str) -> bool {
    let Some(numeric_part) = entity_name.strip_prefix(HTML_NUMERIC_ENTITY_PREFIX) else {
        return entity_name.len() <= MAXIMUM_HTML_ENTITY_NAME_LENGTH
            && entity_name.starts_with(|character: char| character.is_ascii_alphabetic())
            && entity_name
                .chars()
                .all(|character| character.is_ascii_alphanumeric());
    };
    match numeric_part.strip_prefix(HTML_HEXADECIMAL_ENTITY_PREFIXES) {
        Some(hexadecimal_digits) => {
            !hexadecimal_digits.is_empty()
                && hexadecimal_digits
                    .chars()
                    .all(|character| character.is_ascii_hexdigit())
        }
        None => {
            !numeric_part.is_empty()
                && numeric_part
                    .chars()
                    .all(|character| character.is_ascii_digit())
        }
    }
}

fn html_entities_of_line(line: &str) -> Vec<String> {
    line.match_indices(HTML_ENTITY_START)
        .filter_map(|(start, _)| {
            let after_ampersand = &line[start + HTML_ENTITY_START.len_utf8()..];
            let entity_end = after_ampersand.find(HTML_ENTITY_END)?;
            is_html_entity_name(&after_ampersand[..entity_end]).then(|| {
                format!(
                    "{HTML_ENTITY_START}{}{HTML_ENTITY_END}",
                    &after_ampersand[..entity_end]
                )
            })
        })
        .collect()
}

/// Entities outside fenced code and code spans, with their line numbers: an entity can spell a
/// banned word letter by letter, and the claim matcher reads text, not rendered pages.
fn find_html_entities(text: &str) -> Vec<(usize, String)> {
    unfenced_lines(text)
        .into_iter()
        .flat_map(|(line_number, line)| {
            html_entities_of_line(&strip_code_spans_of_line(line))
                .into_iter()
                .map(move |entity| (line_number, entity))
        })
        .collect()
}

/// Every character outside ASCII and the allow-list, and every HTML entity, with file and line.
fn text_form_violations(source: &str, text: &str) -> Vec<String> {
    let mut violations: Vec<String> = Vec::new();
    for (line_index, line) in text.lines().enumerate() {
        for character in line
            .chars()
            .filter(|candidate| !is_allowed_character(*candidate))
        {
            violations.push(format!(
                "{source} line {}: the character U+{:04X} is not allowed. Write it in ASCII, or add it to \
                 ALLOWED_NON_ASCII_CHARACTERS in tests/docs_drift.rs in the same pull request",
                line_index + 1,
                u32::from(character)
            ));
        }
    }
    for (line_number, entity) in find_html_entities(text) {
        violations.push(format!(
            "{source} line {line_number}: the HTML entity {entity} is not allowed outside code spans and fences. \
             Write the character itself"
        ));
    }
    violations
}

fn crate_and_help_texts() -> Vec<(String, String)> {
    let mut texts: Vec<(String, String)> = vec![(
        "Cargo.toml description (CARGO_PKG_DESCRIPTION)".to_string(),
        CRATE_DESCRIPTION.to_string(),
    )];
    collect_clap_help_texts(&Cli::command(), &mut texts);
    texts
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
    assert!(
        !CRATE_DESCRIPTION.trim().is_empty(),
        "{CARGO_TOML_PATH} has an empty description; the gate would pass on nothing. Restore the description."
    );
    let texts = crate_and_help_texts();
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
fn every_checked_text_holds_only_allowed_characters_and_no_html_entities() {
    let mut violations: Vec<String> = Vec::new();
    for path in shipped_document_paths() {
        violations.extend(text_form_violations(&path, &read_repository_text(&path)));
    }
    for (source, text) in crate_and_help_texts() {
        violations.extend(text_form_violations(&source, &text));
    }
    assert!(
        violations.is_empty(),
        "UNREADABLE TEXT FORM, the claim matcher reads text and cannot tell these apart from the plain \
         spelling:\n{}",
        violations.join("\n")
    );
}

#[test]
fn claim_matcher_flags_claims_and_spares_honest_negations() {
    for claim in [
        "It is 40x faster than the paper.",
        "a 3.5 x speedup",
        "A SOTA engine",
        "State-of-the-Art solver",
        "Production-Grade code",
        "runs sub-second",
        "takes < 1-second",
        "It is 40x-faster than the paper.",
        "the state of the art",
        "a state\nof the\nart engine",
        "runs sub second",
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
        "the x faster lane and 40 xylophones",
    ] {
        assert!(
            find_unmeasured_claims(honest).is_empty(),
            "matcher fired on: {honest}"
        );
    }
}

#[test]
fn claim_matcher_folds_dashes_emphasis_underscores_plurals_and_a_plus_sign() {
    for claim in [
        "runs sub\u{2013}second",
        "a 40x\u{2014}faster engine",
        "a state of the **art** engine",
        "A SO**TA** engine",
        "a *state* of the _art_",
        "A SOTAs engine.",
        "the state of the arts",
        "It runs 40x+ faster.",
        "It runs 40 x+ speedup.",
        "a sub_second run",
    ] {
        assert!(
            !find_unmeasured_claims(claim).is_empty(),
            "matcher missed: {claim:?}"
        );
    }
    for honest in [
        "a sub\u{2016}set of the second pass",
        "SOTAx is not a word here",
        "40x+ is not a comparison",
    ] {
        assert!(
            find_unmeasured_claims(honest).is_empty(),
            "matcher fired on: {honest:?}"
        );
    }
}

#[test]
fn a_banned_word_next_to_a_non_ascii_letter_is_part_of_a_longer_word() {
    assert_eq!(
        find_unmeasured_claims("l\u{00E9}sota and \u{00E1}sota"),
        Vec::<String>::new()
    );
    assert_eq!(find_unmeasured_claims("sota\u{00E9}"), Vec::<String>::new());
    assert_eq!(
        find_unmeasured_claims("sota\u{00E9}.sota."),
        vec!["sota".to_string()]
    );
}

#[test]
fn gate_four_rejects_every_character_outside_ascii_and_the_allow_list() {
    for (label, character) in [
        ("Cyrillic O", '\u{041E}'),
        ("word joiner", '\u{2060}'),
        ("left-to-right mark", '\u{200E}'),
        ("combining grapheme joiner", '\u{034F}'),
        ("Mongolian vowel separator", '\u{180E}'),
        ("minus sign", '\u{2212}'),
        ("fullwidth hyphen-minus", '\u{FF0D}'),
        ("small hyphen-minus", '\u{FE63}'),
        ("fullwidth S", '\u{FF33}'),
        ("multiplication X", '\u{2715}'),
        ("fullwidth x", '\u{FF58}'),
        ("multiplication sign", '\u{00D7}'),
        ("non-breaking hyphen", '\u{2011}'),
        ("first Unicode hyphen", '\u{2010}'),
        ("horizontal bar", '\u{2015}'),
        ("soft hyphen", '\u{00AD}'),
        ("zero-width space", '\u{200B}'),
        ("zero-width non-joiner", '\u{200C}'),
        ("zero-width joiner", '\u{200D}'),
        ("byte order mark", '\u{FEFF}'),
        ("no-break space", '\u{00A0}'),
        ("line separator", '\u{2028}'),
    ] {
        let text = format!("first line\nA SO{character}TA engine.");
        let violations = text_form_violations("README.md", &text);
        assert_eq!(violations.len(), 1, "not rejected: {label}");
        let expected_code_point = format!("U+{:04X}", u32::from(character));
        assert!(
            violations[0].starts_with("README.md line 2:")
                && violations[0].contains(&expected_code_point),
            "the message does not name the file, the line and the code point for {label}: {violations:?}"
        );
    }
}

#[test]
fn gate_four_accepts_ascii_and_each_allowed_character() {
    for character in ALLOWED_NON_ASCII_CHARACTERS {
        let text = format!("plain text {character} more text");
        assert!(
            text_form_violations("README.md", &text).is_empty(),
            "an allowed character was rejected: U+{:04X}",
            u32::from(character)
        );
    }
    assert_eq!(
        text_form_violations("README.md", "tabs\tand \"quotes\" and ASCII only\n"),
        Vec::<String>::new()
    );
    assert!(!is_allowed_character('\u{00F1}'));
}

#[test]
fn gate_four_rejects_html_entities_outside_code_spans_and_fences() {
    for entity_text in [
        "A S&#79;TA engine.",
        "A S&#x4F;TA engine.",
        "A S&#X4f;TA engine.",
        "R&amp;D",
        "less &lt; than",
        "a&nbsp;b",
    ] {
        let violations = text_form_violations("README.md", &format!("line one\n{entity_text}\n"));
        assert_eq!(violations.len(), 1, "not rejected: {entity_text}");
        assert!(violations[0].starts_with("README.md line 2:"));
    }
    let exempt = "\x60&amp;\x60 in a span\n\x60\x60\x60html\n&#79;\n\x60\x60\x60\n~~~\n&lt;\n~~~\n";
    assert_eq!(
        text_form_violations("README.md", exempt),
        Vec::<String>::new()
    );
    for not_an_entity in [
        "AT&T and R & D",
        "a &b c; d",
        "&;",
        "&#;",
        "&#xZZ;",
        "&1abc;",
        "x && y; z",
    ] {
        assert!(
            text_form_violations("README.md", not_an_entity).is_empty(),
            "read as an entity: {not_an_entity}"
        );
    }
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
fn a_code_span_closes_only_on_a_run_of_its_own_length() {
    assert_eq!(
        strip_code_spans_of_line("\x60\x60a\x60\x60\x60b\x60\x60 rest"),
        " rest"
    );
    assert_eq!(strip_code_spans_of_line("\x60a\x60\x60b\x60 rest"), " rest");
    assert_eq!(
        strip_code_spans_of_line("\x60\x60\x60a\x60\x60 open"),
        "\x60\x60\x60a\x60\x60 open"
    );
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

#[test]
fn adr_link_check_does_not_count_links_written_as_code_spans() {
    assert!(!links_to_adr(
        "\x60[ADR](docs/adr/0001-a.md)\x60",
        "0001-a.md"
    ));
    assert!(links_to_adr(
        "\x60code\x60 and [ADR](docs/adr/0001-a.md)",
        "0001-a.md"
    ));
}

// Gate 6: the CI workflow equals the text rendered from a typed description, and nothing else is a workflow.

const REQUIRED_CI_CHECK_NAME: &str = "Build, Test & Lint";
const CI_EXPECTED_RUN_COMMANDS: [&str; 5] = [
    "cargo fmt --check",
    "cargo check --verbose",
    "cargo test --verbose",
    "cargo clippy -- -D warnings",
    "cargo build --release --verbose",
];
const CLIPPY_DENY_WARNINGS_FLAGS: &str = "-D warnings";
const CI_CHANGE_INSTRUCTION: &str = "a CI change must edit .github/workflows/ci.yml and CI_WORKFLOW_DESCRIPTION in tests/docs_drift.rs in the same pull request and explain it in the pull request's Guard rails section";
const END_OF_FILE_PLACEHOLDER: &str = "<end of file>";

#[derive(Debug)]
enum WorkflowStepAction {
    UseAction {
        action_reference: &'static str,
        with_components: Option<&'static str>,
    },
    RunCommand {
        command: &'static str,
    },
}

#[derive(Debug)]
struct WorkflowStep {
    step_name: &'static str,
    action: WorkflowStepAction,
}

#[derive(Debug)]
struct CiWorkflowDescription {
    workflow_name: &'static str,
    push_branch: &'static str,
    contents_permission: &'static str,
    terminal_color: &'static str,
    job_identifier: &'static str,
    job_name: &'static str,
    runner: &'static str,
    steps: &'static [WorkflowStep],
}

// A job rename touches job_name here, REQUIRED_CI_CHECK_NAME below, ci.yml and the master ruleset.
const CI_WORKFLOW_DESCRIPTION: CiWorkflowDescription = CiWorkflowDescription {
    workflow_name: "CI",
    push_branch: "master",
    contents_permission: "read",
    terminal_color: "always",
    job_identifier: "test",
    job_name: "Build, Test & Lint",
    runner: "ubuntu-latest",
    steps: &[
        WorkflowStep {
            step_name: "Checkout code",
            action: WorkflowStepAction::UseAction {
                action_reference: "actions/checkout@v4",
                with_components: None,
            },
        },
        WorkflowStep {
            step_name: "Install Rust Toolchain",
            action: WorkflowStepAction::UseAction {
                action_reference: "dtolnay/rust-toolchain@stable",
                with_components: Some("clippy, rustfmt"),
            },
        },
        WorkflowStep {
            step_name: "Rust Cache",
            action: WorkflowStepAction::UseAction {
                action_reference: "Swatinem/rust-cache@v2",
                with_components: None,
            },
        },
        WorkflowStep {
            step_name: "Cargo Fmt",
            action: WorkflowStepAction::RunCommand {
                command: "cargo fmt --check",
            },
        },
        WorkflowStep {
            step_name: "Cargo Check",
            action: WorkflowStepAction::RunCommand {
                command: "cargo check --verbose",
            },
        },
        WorkflowStep {
            step_name: "Cargo Test",
            action: WorkflowStepAction::RunCommand {
                command: "cargo test --verbose",
            },
        },
        WorkflowStep {
            step_name: "Cargo Clippy",
            action: WorkflowStepAction::RunCommand {
                command: "cargo clippy -- -D warnings",
            },
        },
        WorkflowStep {
            step_name: "Release Build Verification",
            action: WorkflowStepAction::RunCommand {
                command: "cargo build --release --verbose",
            },
        },
    ],
};

fn render_workflow_step(step: &WorkflowStep) -> String {
    let step_header = format!("      - name: {}", step.step_name);
    match &step.action {
        WorkflowStepAction::UseAction {
            action_reference,
            with_components: None,
        } => format!("{step_header}\n        uses: {action_reference}"),
        WorkflowStepAction::UseAction {
            action_reference,
            with_components: Some(components),
        } => format!(
            "{step_header}\n        uses: {action_reference}\n        with:\n          components: {components}"
        ),
        WorkflowStepAction::RunCommand { command } => {
            format!("{step_header}\n        run: {command}")
        }
    }
}

/// The canonical text of the workflow. Steps are separated by one blank line, as in the file.
fn render_ci_workflow(description: &CiWorkflowDescription) -> String {
    let header_lines: Vec<String> = vec![
        format!("name: {}", description.workflow_name),
        String::new(),
        "on:".to_string(),
        "  push:".to_string(),
        format!("    branches: [ {} ]", description.push_branch),
        "  pull_request:".to_string(),
        String::new(),
        "permissions:".to_string(),
        format!("  contents: {}", description.contents_permission),
        String::new(),
        "env:".to_string(),
        format!("  CARGO_TERM_COLOR: {}", description.terminal_color),
        String::new(),
        "jobs:".to_string(),
        format!("  {}:", description.job_identifier),
        format!("    name: {}", description.job_name),
        format!("    runs-on: {}", description.runner),
        "    steps:".to_string(),
    ];
    let step_blocks: Vec<String> = description.steps.iter().map(render_workflow_step).collect();
    format!(
        "{}\n{}\n",
        header_lines.join("\n"),
        step_blocks.join("\n\n")
    )
}

fn rendered_ci_workflow() -> String {
    render_ci_workflow(&CI_WORKFLOW_DESCRIPTION)
}

/// Lines split on LF, CRLF and a lone CR, because YAML reads all three as line breaks.
fn split_workflow_lines(text: &str) -> Vec<String> {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .split('\n')
        .map(str::to_string)
        .collect()
}

fn trimmed_workflow_lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = split_workflow_lines(text)
        .iter()
        .map(|line| line.trim_end().to_string())
        .collect();
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    lines
}

/// The first line where the two texts differ, as (1-based line number, actual line, rendered line).
fn first_differing_line(actual_text: &str, rendered_text: &str) -> Option<(usize, String, String)> {
    let actual_lines = trimmed_workflow_lines(actual_text);
    let rendered_lines = trimmed_workflow_lines(rendered_text);
    (0..actual_lines.len().max(rendered_lines.len())).find_map(|index| {
        let actual_line = actual_lines
            .get(index)
            .map_or(END_OF_FILE_PLACEHOLDER, String::as_str);
        let rendered_line = rendered_lines
            .get(index)
            .map_or(END_OF_FILE_PLACEHOLDER, String::as_str);
        (actual_line != rendered_line).then(|| {
            (
                index + 1,
                actual_line.to_string(),
                rendered_line.to_string(),
            )
        })
    })
}

/// A tab, a control character or a non-ASCII character is a violation wherever it stands, even in
/// trailing whitespace that the line comparison ignores.
fn ci_workflow_character_problem(workflow_text: &str) -> Option<String> {
    split_workflow_lines(workflow_text)
        .iter()
        .enumerate()
        .find_map(|(line_index, line)| {
            line.chars()
                .find(|character| !character.is_ascii() || character.is_control())
                .map(|character| {
                    format!(
                        "GATE WEAKENED: {CI_WORKFLOW_PATH} line {} holds the character U+{:04X}; \
                         a workflow line may hold only printable ASCII. Remove it.",
                        line_index + 1,
                        u32::from(character)
                    )
                })
        })
}

/// None when the workflow is the rendered text, else the message that names the first differing line.
fn ci_workflow_problem(workflow_text: &str, rendered_text: &str) -> Option<String> {
    if let Some(character_problem) = ci_workflow_character_problem(workflow_text) {
        return Some(character_problem);
    }
    first_differing_line(workflow_text, rendered_text).map(
        |(line_number, actual_line, rendered_line)| {
            format!(
                "GATE WEAKENED: {CI_WORKFLOW_PATH} differs from the text rendered from CI_WORKFLOW_DESCRIPTION \
                 at line {line_number}.\nworkflow: {actual_line:?}\nrendered: {rendered_line:?}\n\
                 {CI_CHANGE_INSTRUCTION}."
            )
        },
    )
}

fn ci_directory_problems(workflow_file_names: &[String], has_local_actions: bool) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    if workflow_file_names != [CI_WORKFLOW_FILE_NAME] {
        problems.push(format!(
            "{CI_WORKFLOW_DIRECTORY_PATH} holds {workflow_file_names:?} and must hold exactly [{CI_WORKFLOW_FILE_NAME:?}]. \
             A second workflow is not rendered from CI_WORKFLOW_DESCRIPTION and could report the required check name; \
             delete it or describe it in tests/docs_drift.rs in its own pull request"
        ));
    }
    if has_local_actions {
        problems.push(format!(
            "{LOCAL_ACTIONS_DIRECTORY_PATH} exists. A local action runs code the description cannot show; \
             delete the directory"
        ));
    }
    problems
}

#[test]
fn ci_workflow_equals_the_text_rendered_from_its_typed_description() {
    let workflow_text = read_repository_text(CI_WORKFLOW_PATH);
    if let Some(problem) = ci_workflow_problem(&workflow_text, &rendered_ci_workflow()) {
        panic!("{problem}");
    }
}

#[test]
fn only_ci_yml_is_a_workflow_and_there_is_no_local_action() {
    let workflow_file_names = list_files_under(&repository_file(CI_WORKFLOW_DIRECTORY_PATH));
    let has_local_actions = repository_file(LOCAL_ACTIONS_DIRECTORY_PATH).exists();
    let problems = ci_directory_problems(&workflow_file_names, has_local_actions);
    assert!(problems.is_empty(), "GATE WEAKENED: {problems:?}");
}

#[test]
fn ci_directory_check_rejects_a_second_workflow_in_any_form_and_local_actions() {
    let only_ci = vec!["ci.yml".to_string()];
    assert_eq!(ci_directory_problems(&only_ci, false), Vec::<String>::new());
    for (label, file_names) in [
        ("second workflow", vec!["ci.yml", "other.yml"]),
        ("yaml extension", vec!["ci.yml", "ci.yaml"]),
        ("nested workflow", vec!["ci.yml", "sub/ci.yml"]),
        ("renamed ci", vec!["CI.yml"]),
        ("no workflow", Vec::new()),
        ("disabled copy", vec!["ci.yml", "ci.yml.disabled"]),
    ] {
        let names: Vec<String> = file_names.into_iter().map(str::to_string).collect();
        assert_eq!(
            ci_directory_problems(&names, false).len(),
            1,
            "not rejected: {label}"
        );
    }
    assert_eq!(ci_directory_problems(&only_ci, true).len(), 1);
}

#[test]
fn ci_description_runs_every_required_check_in_order_under_the_required_job_name() {
    assert_eq!(CI_WORKFLOW_DESCRIPTION.job_name, REQUIRED_CI_CHECK_NAME);
    let run_commands: Vec<&str> = CI_WORKFLOW_DESCRIPTION
        .steps
        .iter()
        .filter_map(|step| match step.action {
            WorkflowStepAction::RunCommand { command } => Some(command),
            WorkflowStepAction::UseAction { .. } => None,
        })
        .collect();
    assert_eq!(run_commands, CI_EXPECTED_RUN_COMMANDS);
    assert!(run_commands[3].contains(CLIPPY_DENY_WARNINGS_FLAGS));
    let rendered_text = rendered_ci_workflow();
    assert!(rendered_text.contains(&format!("    name: {REQUIRED_CI_CHECK_NAME}\n")));
    assert_eq!(rendered_text.matches("\njobs:\n").count(), 1);
    assert_eq!(rendered_text.matches("    runs-on: ").count(), 1);
}

fn rendered_workflow_with(replaced_text: &str, replacement_text: &str) -> String {
    let rendered_text = rendered_ci_workflow();
    assert_eq!(
        rendered_text.matches(replaced_text).count(),
        1,
        "the regression input must anchor on text that occurs once in the rendered workflow: {replaced_text:?}"
    );
    rendered_text.replacen(replaced_text, replacement_text, 1)
}

const TEST_STEP_NAME_LINE: &str = "      - name: Cargo Test\n";
const CLIPPY_STEP_NAME_LINE: &str = "      - name: Cargo Clippy\n";
/// The job name line as rendered, derived so that a job rename does not touch the regression rows.
fn job_name_line() -> String {
    format!("    name: {}\n", CI_WORKFLOW_DESCRIPTION.job_name)
}

fn job_name_text() -> String {
    format!("name: {}", CI_WORKFLOW_DESCRIPTION.job_name)
}

const RUNNER_LINE: &str = "    runs-on: ubuntu-latest\n";
const COLOR_ENV_LINE: &str = "  CARGO_TERM_COLOR: always";
const TRIGGER_BLOCK: &str = "on:\n  push:\n    branches: [ master ]\n  pull_request:\n";
const RELEASE_STEP_BLOCK: &str =
    "\n\n      - name: Release Build Verification\n        run: cargo build --release --verbose";

fn weakened_command_workflow_texts() -> Vec<(&'static str, String)> {
    let test_command = "run: cargo test --verbose";
    let clippy_command = "run: cargo clippy -- -D warnings";
    vec![
        ("|| true suffix", rendered_workflow_with(test_command, "run: cargo test --verbose || true")),
        ("skip flag", rendered_workflow_with(test_command, "run: cargo test --verbose -- --skip docs_drift")),
        ("--no-run", rendered_workflow_with(test_command, "run: cargo test --verbose --no-run")),
        ("clippy allow", rendered_workflow_with(clippy_command, "run: cargo clippy -- -D warnings -A clippy::pedantic")),
        ("custom shell", rendered_workflow_with(test_command, "run: cargo test --verbose\n        shell: bash -c 'exit 0' {0}")),
        ("block-scalar decoy", rendered_workflow_with(test_command, "run: |\n          run: cargo test --verbose")),
        ("removed cargo check", rendered_workflow_with("      - name: Cargo Check\n        run: cargo check --verbose\n\n", "")),
        ("removed release build", rendered_workflow_with(RELEASE_STEP_BLOCK, "")),
        ("dash run form", rendered_workflow_with("        run: cargo fmt --check", "      - run: cargo fmt --check")),
        ("swapped fmt and check", rendered_workflow_with("      - name: Cargo Fmt\n        run: cargo fmt --check\n\n      - name: Cargo Check\n        run: cargo check --verbose", "      - name: Cargo Check\n        run: cargo check --verbose\n\n      - name: Cargo Fmt\n        run: cargo fmt --check")),
    ]
}

fn weakened_trigger_and_key_workflow_texts() -> Vec<(&'static str, String)> {
    vec![
        (
            "step if: false",
            rendered_workflow_with(
                TEST_STEP_NAME_LINE,
                &format!("{TEST_STEP_NAME_LINE}        if: false\n"),
            ),
        ),
        (
            "job-level if",
            rendered_workflow_with(RUNNER_LINE, &format!("{RUNNER_LINE}    if: false\n")),
        ),
        (
            "RUSTFLAGS env",
            rendered_workflow_with(
                COLOR_ENV_LINE,
                &format!("{COLOR_ENV_LINE}\n  RUSTFLAGS: --cap-lints allow"),
            ),
        ),
        (
            "removed pull_request trigger",
            rendered_workflow_with("  pull_request:\n", ""),
        ),
        (
            "pull_request branches filter",
            rendered_workflow_with(
                "  pull_request:\n",
                "  pull_request:\n    branches: [ nowhere ]\n",
            ),
        ),
        (
            "paths-ignore",
            rendered_workflow_with(
                "  pull_request:\n",
                "  pull_request:\n    paths-ignore: [ '**' ]\n",
            ),
        ),
        (
            "widened push",
            rendered_workflow_with("branches: [ master ]", "branches: [ '**' ]"),
        ),
        (
            "write permissions",
            rendered_workflow_with("contents: read", "contents: write"),
        ),
        (
            "needs decoy",
            rendered_workflow_with(RUNNER_LINE, &format!("{RUNNER_LINE}    needs: other\n")),
        ),
        (
            "continue-on-error",
            rendered_workflow_with(
                TEST_STEP_NAME_LINE,
                &format!("{TEST_STEP_NAME_LINE}        continue-on-error: true\n"),
            ),
        ),
        (
            "renamed job",
            rendered_workflow_with(&job_name_text(), "name: Quick check"),
        ),
        (
            "quoted job name",
            rendered_workflow_with(
                &job_name_text(),
                &format!("name: \"{}\"", CI_WORKFLOW_DESCRIPTION.job_name),
            ),
        ),
        (
            "folded scalar",
            rendered_workflow_with("name: CI\n", "name: CI\nrun-name: >-\n  decoy\n"),
        ),
        (
            "block scalar outside run",
            rendered_workflow_with("name: CI\n", "name: CI\nrun-name: |\n  pull_request:\n"),
        ),
    ]
}

fn weakened_action_and_hook_workflow_texts() -> Vec<(&'static str, String)> {
    let checkout_action = "uses: actions/checkout@v4";
    vec![
        (
            "local composite action",
            rendered_workflow_with(checkout_action, "uses: ./.github/actions/setup"),
        ),
        (
            "third-party swap",
            rendered_workflow_with(
                "uses: Swatinem/rust-cache@v2",
                "uses: evil-org/rust-cache@v2",
            ),
        ),
        (
            "other version tag",
            rendered_workflow_with(checkout_action, "uses: actions/checkout@v3"),
        ),
        (
            "quoted action",
            rendered_workflow_with(checkout_action, "uses: \"actions/checkout@v4\""),
        ),
        (
            "trailing comment on an action",
            rendered_workflow_with(checkout_action, "uses: actions/checkout@v4 # pinned by tag"),
        ),
        (
            "added action",
            rendered_workflow_with(
                "      - name: Cargo Fmt\n",
                "      - uses: actions/setup-node@v4\n      - name: Cargo Fmt\n",
            ),
        ),
        (
            "job container",
            rendered_workflow_with(
                RUNNER_LINE,
                &format!("{RUNNER_LINE}    container: attacker/fake-cargo:latest\n"),
            ),
        ),
        (
            "job services",
            rendered_workflow_with(
                RUNNER_LINE,
                &format!("{RUNNER_LINE}    services:\n      stub:\n        image: x\n"),
            ),
        ),
        (
            "workflow defaults",
            rendered_workflow_with("jobs:\n", "defaults:\n  run:\n    shell: bash\njobs:\n"),
        ),
        (
            "step working-directory",
            rendered_workflow_with(
                TEST_STEP_NAME_LINE,
                &format!("{TEST_STEP_NAME_LINE}        working-directory: .github/stub\n"),
            ),
        ),
        (
            "BASH_ENV",
            rendered_workflow_with(
                COLOR_ENV_LINE,
                &format!("{COLOR_ENV_LINE}\n  BASH_ENV: .github/hook.sh"),
            ),
        ),
        (
            "GITHUB_ENV",
            rendered_workflow_with(
                COLOR_ENV_LINE,
                &format!("{COLOR_ENV_LINE}\n  GITHUB_ENV: .github/file"),
            ),
        ),
        (
            "toolchain input",
            rendered_workflow_with(
                "          components: clippy, rustfmt",
                "          components: clippy, rustfmt\n          toolchain: nightly",
            ),
        ),
    ]
}

fn weakened_quoting_workflow_texts() -> Vec<(&'static str, String)> {
    vec![
        (
            "quoted shell key",
            rendered_workflow_with(
                TEST_STEP_NAME_LINE,
                &format!("{TEST_STEP_NAME_LINE}        \"shell\": true {{0}}\n"),
            ),
        ),
        (
            "quoted if key",
            rendered_workflow_with(
                TEST_STEP_NAME_LINE,
                &format!("{TEST_STEP_NAME_LINE}        \"if\": false\n"),
            ),
        ),
        (
            "single-quoted key",
            rendered_workflow_with(
                TEST_STEP_NAME_LINE,
                &format!("{TEST_STEP_NAME_LINE}        'if': false\n"),
            ),
        ),
        (
            "escaped key",
            rendered_workflow_with(
                TEST_STEP_NAME_LINE,
                &format!("{TEST_STEP_NAME_LINE}        \"continue\\x2Don-error\": true\n"),
            ),
        ),
        (
            "escaped env key",
            rendered_workflow_with(
                COLOR_ENV_LINE,
                &format!("{COLOR_ENV_LINE}\n  \"RUST\\x46LAGS\": x"),
            ),
        ),
        (
            "space before colon",
            rendered_workflow_with(
                TEST_STEP_NAME_LINE,
                &format!("{TEST_STEP_NAME_LINE}        run : echo decoy\n"),
            ),
        ),
    ]
}

/// The round-three attacks that the line-based policy let through: each edit is the exact text of the attack.
fn round_three_workflow_texts() -> Vec<(&'static str, String)> {
    let job_renamed_with_decoy = rendered_workflow_with(&job_name_line(), "    name: Quick\n")
        .replacen(
            "        uses: actions/checkout@v4\n",
            &format!(
                "        uses: actions/checkout@v4\n        with:\n          {}\n",
                job_name_text()
            ),
            1,
        );
    let second_job_with_the_required_name = format!(
        "{}\n  gate:\n{}    runs-on: ubuntu-latest\n    steps:\n      - name: Checkout code\n        uses: actions/checkout@v4\n",
        rendered_workflow_with(&job_name_line(), "    name: Tests\n"),
        job_name_line()
    );
    vec![
        ("B1 flow mapping step with an unlisted action", rendered_workflow_with(CLIPPY_STEP_NAME_LINE, &format!("      - {{ name: Hook, uses: evil-org/action@v1 }}\n\n{CLIPPY_STEP_NAME_LINE}"))),
        ("B3 explicit key", rendered_workflow_with("        run: cargo test --verbose", "        run: cargo test --verbose\n        ? shell\n        : \"true {0}\"")),
        ("B5a If key in other case", rendered_workflow_with(TEST_STEP_NAME_LINE, &format!("{TEST_STEP_NAME_LINE}        If: false\n"))),
        ("B5b Continue-On-Error key in other case", rendered_workflow_with(TEST_STEP_NAME_LINE, &format!("{TEST_STEP_NAME_LINE}        Continue-On-Error: true\n"))),
        ("B6 decoy triggers in a quoted scalar", rendered_workflow_with(TRIGGER_BLOCK, "run-name: '\n  pull_request:\n  push:\n    branches: [ master ]\n  '\non:\n  workflow_dispatch:\n")),
        ("B8 self-hosted runner", rendered_workflow_with(RUNNER_LINE, "    runs-on: self-hosted\n")),
        ("B11 lone CR hides a quoted key", rendered_workflow_with(TEST_STEP_NAME_LINE, "      - name: Cargo Test\r        \"if\": false\n")),
        ("B12 second job with the required name", second_job_with_the_required_name),
        ("B46 flow mapping with quoted keys", rendered_workflow_with(CLIPPY_STEP_NAME_LINE, &format!("      - {{ name: Hook, \"if\": false, \"shell\": \"true {{0}}\", \"uses\": \"evil/x@v1\" }}\n\n{CLIPPY_STEP_NAME_LINE}"))),
        ("N12 job-level permissions", rendered_workflow_with(RUNNER_LINE, &format!("    permissions:\n      contents: write\n{RUNNER_LINE}"))),
        ("N13 job renamed, name kept as a with input", job_renamed_with_decoy),
    ]
}

fn all_bad_workflow_texts() -> Vec<(&'static str, String)> {
    let mut bad_texts = weakened_command_workflow_texts();
    bad_texts.extend(weakened_trigger_and_key_workflow_texts());
    bad_texts.extend(weakened_action_and_hook_workflow_texts());
    bad_texts.extend(weakened_quoting_workflow_texts());
    bad_texts.extend(round_three_workflow_texts());
    bad_texts
}

#[test]
fn every_known_bad_workflow_differs_from_the_rendered_text_and_names_the_first_differing_line() {
    let rendered_text = rendered_ci_workflow();
    let bad_texts = all_bad_workflow_texts();
    assert!(bad_texts.len() > 40, "the table of bad workflows shrank");
    for (label, bad_text) in &bad_texts {
        let problem = ci_workflow_problem(bad_text, &rendered_text)
            .unwrap_or_else(|| panic!("the gate accepted this bad workflow: {label}"));
        let (line_number, actual_line, rendered_line) =
            first_differing_line(bad_text, &rendered_text)
                .unwrap_or_else(|| panic!("no differing line for: {label}"));
        let actual_lines = trimmed_workflow_lines(bad_text);
        let rendered_lines = trimmed_workflow_lines(&rendered_text);
        assert_eq!(
            actual_lines[..line_number - 1],
            rendered_lines[..line_number - 1],
            "an earlier line differs for: {label}"
        );
        assert_ne!(actual_line, rendered_line, "{label}");
        assert!(
            problem.contains(&format!("at line {line_number}.")),
            "the message does not name line {line_number} for {label}: {problem}"
        );
    }
}

#[test]
fn a_tab_a_control_character_or_a_non_ascii_character_in_a_workflow_is_named_with_its_line() {
    let rendered_text = rendered_ci_workflow();
    for (label, edited_text, expected_line, expected_code_point) in [
        (
            "tab indent",
            rendered_workflow_with("        run: cargo fmt --check", "\trun: cargo fmt --check"),
            31,
            "U+0009",
        ),
        (
            "Cyrillic letter in a name",
            rendered_workflow_with("Rust Cache", "Rust Cach\u{0435}"),
            27,
            "U+0435",
        ),
        (
            "no-break space after a command",
            rendered_workflow_with("cargo fmt --check", "cargo fmt --check\u{00A0}"),
            31,
            "U+00A0",
        ),
        (
            "form feed after a command",
            rendered_workflow_with("cargo fmt --check", "cargo fmt --check\u{000C}"),
            31,
            "U+000C",
        ),
        (
            "zero-width space in a trailing position",
            rendered_workflow_with("cargo test --verbose", "cargo test --verbose\u{200B}"),
            37,
            "U+200B",
        ),
    ] {
        let problem = ci_workflow_problem(&edited_text, &rendered_text)
            .unwrap_or_else(|| panic!("the gate accepted: {label}"));
        assert!(
            problem.contains(&format!("line {expected_line} "))
                && problem.contains(expected_code_point),
            "wrong message for {label}: {problem}"
        );
    }
}

#[test]
fn the_comparison_ignores_only_line_ending_style_and_trailing_whitespace() {
    let rendered_text = rendered_ci_workflow();
    assert_eq!(ci_workflow_problem(&rendered_text, &rendered_text), None);
    let variants = [
        ("CRLF", rendered_text.replace('\n', "\r\n")),
        ("lone CR", rendered_text.replace('\n', "\r")),
        ("trailing spaces", rendered_text.replace('\n', "   \n")),
        ("trailing blank lines", format!("{rendered_text}\n\n  \n")),
        ("no final newline", rendered_text.trim_end().to_string()),
    ];
    for (label, variant) in &variants {
        assert_eq!(
            ci_workflow_problem(variant, &rendered_text),
            None,
            "rejected: {label}"
        );
    }
}

#[test]
fn the_first_differing_line_is_numbered_from_one_and_the_end_of_file_is_named() {
    let rendered_text = rendered_ci_workflow();
    let quoted_name = rendered_workflow_with(
        &job_name_text(),
        &format!("name: \"{}\"", CI_WORKFLOW_DESCRIPTION.job_name),
    );
    let name_line_number = rendered_text
        .lines()
        .position(|line| line.trim() == job_name_text())
        .expect("the rendered workflow names its job")
        + 1;
    let (line_number, actual_line, rendered_line) =
        first_differing_line(&quoted_name, &rendered_text).expect("a quoted name is an edit");
    assert_eq!(line_number, name_line_number);
    assert!(actual_line.contains('"') && !rendered_line.contains('"'));
    let truncated = rendered_workflow_with(RELEASE_STEP_BLOCK, "");
    let (_, truncated_actual, _) =
        first_differing_line(&truncated, &rendered_text).expect("a removed step is an edit");
    assert_eq!(truncated_actual, END_OF_FILE_PLACEHOLDER);
    let lone_carriage_return_split = rendered_workflow_with(
        TEST_STEP_NAME_LINE,
        "      - name: Cargo Test\r        \"if\": false\n",
    );
    let (split_line_number, split_actual, _) =
        first_differing_line(&lone_carriage_return_split, &rendered_text)
            .expect("a lone CR is a line break");
    assert_eq!(split_actual, "        \"if\": false");
    assert_eq!(
        split_line_number,
        trimmed_workflow_lines(&rendered_text)
            .iter()
            .position(|line| line == "      - name: Cargo Test")
            .expect("the test step is rendered")
            + 2
    );
}

// Gate 7: every relative markdown link in a shipped document points at an existing file.

/// The destination of an inline link: angle brackets allow spaces, otherwise it ends at a space or ")".
fn inline_link_destination(text_after_opening: &str) -> Option<&str> {
    let text_after_opening = text_after_opening.trim_start();
    if let Some(angle_destination) = text_after_opening.strip_prefix('<') {
        return angle_destination
            .split_once('>')
            .map(|(destination, _)| destination);
    }
    let destination_end =
        text_after_opening.find(|character: char| character == ')' || character.is_whitespace())?;
    Some(&text_after_opening[..destination_end])
}

/// The text after the label of a reference definition line such as "[label]: path".
fn split_reference_definition(line: &str) -> Option<&str> {
    let after_bracket = line.trim_start().strip_prefix('[')?;
    let (label, after_label) = after_bracket.split_once(REFERENCE_DEFINITION_SEPARATOR)?;
    (!label.is_empty() && !label.starts_with(FOOTNOTE_LABEL_PREFIX)).then_some(after_label)
}

/// The destination of a reference definition line such as "[label]: path".
fn reference_definition_destination(line: &str) -> Option<&str> {
    let destination_text = split_reference_definition(line)?.trim_start();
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

/// Inline links and reference definitions outside fenced code and code spans, without anchor or query.
fn extract_relative_link_targets(markdown_text: &str) -> Vec<String> {
    let visible_text = strip_code_spans(&strip_fenced_code(markdown_text));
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

/// True when every component of the path exists in its directory with exactly this letter case.
/// The listing is compared name by name because a case-insensitive file system answers yes to a
/// wrong-case path that the Linux runner then fails to find.
fn exists_with_exact_letter_case(root_directory: &Path, relative_path: &Path) -> bool {
    let mut current_directory = root_directory.to_path_buf();
    for component in relative_path.components() {
        let Component::Normal(component_name) = component else {
            return false;
        };
        let Ok(entries) = std::fs::read_dir(&current_directory) else {
            return false;
        };
        let has_exact_entry = entries
            .filter_map(Result::ok)
            .any(|entry| entry.file_name() == component_name);
        if !has_exact_entry {
            return false;
        }
        current_directory.push(component_name);
    }
    true
}

#[test]
fn every_relative_markdown_link_resolves_to_an_existing_file() {
    for document_path in shipped_document_paths() {
        for link_target in extract_relative_link_targets(&read_repository_text(&document_path)) {
            let resolved_path = resolve_relative_link(&document_path, &link_target)
                .unwrap_or_else(|| {
                    panic!(
                        "LINK ABOVE ROOT: {document_path} links to {link_target:?}, which climbs above the repository root. \
                         Fix the link."
                    )
                });
            assert!(
                exists_with_exact_letter_case(&repository_file(""), &resolved_path),
                "BROKEN LINK: {document_path} links to {link_target:?}, which resolves to {} and does not exist \
                 with exactly that letter case. Fix the link or restore the file.",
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

#[test]
fn link_extraction_trims_destinations_and_skips_links_written_as_code_spans() {
    let markdown = "[x]( docs/a.md ) [y](\n  docs/b.md) [z](  <docs/c d.md> ) [w]( )\n\
                    \x60[code](docs/nope.md)\x60 and \x60\x60[double](docs/nope2.md)\x60\x60 and [real](docs/real.md)\n";
    assert_eq!(
        extract_relative_link_targets(markdown),
        vec!["docs/a.md", "docs/b.md", "docs/c d.md", "docs/real.md"]
    );
}

#[test]
fn link_extraction_treats_protocol_relative_destinations_as_external() {
    assert_eq!(
        extract_relative_link_targets(
            "[a](//example.org/x) [b](/docs/b.md)\n\n[r]: //example.org/y\n"
        ),
        vec!["/docs/b.md"]
    );
}

#[test]
fn a_link_target_must_exist_with_the_same_letter_case_in_every_component() {
    let scratch_directory =
        std::env::temp_dir().join(format!("bss-docs-drift-case-{}", std::process::id()));
    std::fs::create_dir_all(scratch_directory.join("Docs")).expect("create the scratch directory");
    std::fs::write(scratch_directory.join("Docs").join("Guide.md"), "a").expect("write a file");
    let results = [
        exists_with_exact_letter_case(&scratch_directory, Path::new("Docs/Guide.md")),
        exists_with_exact_letter_case(&scratch_directory, Path::new("Docs")),
        exists_with_exact_letter_case(&scratch_directory, Path::new("docs/Guide.md")),
        exists_with_exact_letter_case(&scratch_directory, Path::new("Docs/guide.md")),
        exists_with_exact_letter_case(&scratch_directory, Path::new("Docs/Missing.md")),
        exists_with_exact_letter_case(&scratch_directory, Path::new("Docs/Guide.md/x")),
    ];
    std::fs::remove_dir_all(&scratch_directory).expect("remove the scratch directory");
    assert_eq!(results, [true, true, false, false, false, false]);
    assert!(exists_with_exact_letter_case(
        &repository_file(""),
        Path::new("README.md")
    ));
    assert!(!exists_with_exact_letter_case(
        &repository_file(""),
        Path::new("readme.md")
    ));
}

#[test]
fn every_gate_reads_files_under_docs_adr_whatever_their_extension() {
    let adr_files = vec![
        "0001-a.md".to_string(),
        "0004-new.markdown".to_string(),
        "notes.txt".to_string(),
        "nested/0005.rst".to_string(),
    ];
    let document_paths = shipped_document_paths_with(&adr_files);
    for expected in [
        "docs/adr/0001-a.md",
        "docs/adr/0004-new.markdown",
        "docs/adr/notes.txt",
        "docs/adr/nested/0005.rst",
        README_PATH,
        PULL_REQUEST_TEMPLATE_PATH,
    ] {
        assert!(
            document_paths.iter().any(|path| path == expected),
            "not read: {expected}"
        );
    }
}

// Gate 8: forms of Markdown that the readers of gates 2, 4, 5 and 7 cannot read fail with a message.

/// The text after any block quote markers and list markers, and whether there were any.
fn strip_container_prefixes(line: &str) -> (&str, bool) {
    let mut remaining_text = line.trim_start();
    let mut has_container_prefix = false;
    loop {
        if let Some(after_marker) = remaining_text.strip_prefix(BLOCK_QUOTE_MARKER) {
            remaining_text = after_marker.trim_start();
        } else if let Some(after_marker) = strip_list_marker(remaining_text) {
            remaining_text = after_marker.trim_start();
        } else {
            return (remaining_text, has_container_prefix);
        }
        has_container_prefix = true;
    }
}

fn strip_ordered_list_number(trimmed_line: &str) -> Option<&str> {
    let digit_count = trimmed_line
        .chars()
        .take_while(char::is_ascii_digit)
        .count();
    if digit_count == 0 || digit_count > MAXIMUM_ORDERED_LIST_DIGITS {
        return None;
    }
    trimmed_line[digit_count..].strip_prefix(ORDERED_LIST_DELIMITERS)
}

fn strip_list_marker(trimmed_line: &str) -> Option<&str> {
    let after_marker = trimmed_line
        .strip_prefix(LIST_BULLET_CHARACTERS)
        .or_else(|| strip_ordered_list_number(trimmed_line))?;
    after_marker.strip_prefix(char::is_whitespace)
}

fn find_html_link_attributes(line_without_code_spans: &str) -> Vec<&'static str> {
    let lowercase_line = line_without_code_spans.to_ascii_lowercase();
    HTML_LINK_ATTRIBUTE_NAMES
        .iter()
        .copied()
        .filter(|attribute_name| {
            lowercase_line
                .match_indices(attribute_name)
                .any(|(start, _)| {
                    let before = lowercase_line[..start].chars().next_back();
                    let after_name = lowercase_line[start + attribute_name.len()..].trim_start();
                    !before.is_some_and(is_word_character)
                        && after_name.starts_with(HTML_ATTRIBUTE_ASSIGNMENT)
                })
        })
        .collect()
}

/// Each violation names the file, the line and what to write instead. Fenced code is skipped, as
/// the readers skip it; a fence the readers do not see as a fence is itself reported here.
fn unreadable_markdown_violations(document_path: &str, markdown_text: &str) -> Vec<String> {
    let mut violations: Vec<String> = Vec::new();
    for (line_number, line) in unfenced_lines(markdown_text) {
        let (content, has_container_prefix) = strip_container_prefixes(line);
        if has_container_prefix && parse_fence_line(content).is_some() {
            violations.push(format!(
                "{document_path} line {line_number}: a code fence opens inside a list item or a block quote, \
                 and the readers of the gates do not see it. Put the fence on its own line, with no list \
                 marker or > before it"
            ));
        }
        if let Some(after_label) = split_reference_definition(content) {
            if has_container_prefix {
                violations.push(format!(
                    "{document_path} line {line_number}: a reference definition inside a list item or a block quote \
                     is not read. Write it at the start of its own line, or write an inline link ](path) instead"
                ));
            } else if after_label.trim().is_empty() {
                violations.push(format!(
                    "{document_path} line {line_number}: a reference definition with its destination on the next line \
                     is not read. Write the destination on the same line: [label]: path"
                ));
            }
        }
        for attribute_name in find_html_link_attributes(&strip_code_spans_of_line(line)) {
            violations.push(format!(
                "{document_path} line {line_number}: an HTML {attribute_name} attribute is not read by the link gate. \
                 Write a markdown link [text](path) instead"
            ));
        }
    }
    violations
}

#[test]
fn shipped_documents_hold_only_markdown_forms_the_readers_can_read() {
    let mut violations: Vec<String> = Vec::new();
    for document_path in shipped_document_paths() {
        violations.extend(unreadable_markdown_violations(
            &document_path,
            &read_repository_text(&document_path),
        ));
    }
    assert!(
        violations.is_empty(),
        "UNREADABLE FORM:\n{}",
        violations.join("\n")
    );
}

#[test]
fn a_fence_opened_inside_a_list_item_or_block_quote_fails_with_file_and_line() {
    let fence = "\x60\x60\x60";
    for opening_line in [
        format!("- {fence}text"),
        format!("* {fence}text"),
        format!("+ {fence}"),
        format!("1. {fence}text"),
        format!("12) {fence}text"),
        format!("> {fence}text"),
        format!(">{fence}text"),
        format!("> - {fence}text"),
        "  - ~~~text".to_string(),
        format!("- > {fence}"),
    ] {
        let document = format!("intro\n{opening_line}\n[x](docs/nope.md)\n{fence}\n");
        let violations = unreadable_markdown_violations("README.md", &document);
        assert_eq!(violations.len(), 1, "not reported: {opening_line}");
        assert!(
            violations[0].starts_with("README.md line 2: a code fence opens inside"),
            "{opening_line}: {violations:?}"
        );
    }
}

#[test]
fn readable_fences_and_list_items_are_not_reported() {
    let fence = "\x60\x60\x60";
    let document = format!(
        "- item with \x60code\x60 inline\n- item\n\n  {fence}text\n  code\n  {fence}\n\n1. step\n\n{fence}\n- {fence}\n> [r]: docs/in-fence.md\n<a href=\"x\">\n{fence}\n\n> quote\n- [ ] task\n- [x] done\n"
    );
    assert_eq!(
        unreadable_markdown_violations("README.md", &document),
        Vec::<String>::new()
    );
}

#[test]
fn a_reference_definition_that_the_reader_cannot_read_fails_with_file_and_line() {
    for (label, definition_text, expected_text) in [
        (
            "destination on the next line",
            "[r]:\n    docs/nope.md",
            "destination on the next line",
        ),
        (
            "destination on the next line, trailing spaces",
            "[r]:   \ndocs/nope.md",
            "destination on the next line",
        ),
        (
            "inside a list item",
            "- [r]: docs/nope.md",
            "inside a list item or a block quote",
        ),
        (
            "inside a numbered item",
            "1. [r]: docs/nope.md",
            "inside a list item or a block quote",
        ),
        (
            "inside a block quote",
            "> [r]: docs/nope.md",
            "inside a list item or a block quote",
        ),
        (
            "inside a quoted list item",
            "> - [r]: docs/nope.md",
            "inside a list item or a block quote",
        ),
    ] {
        let document = format!("intro\n{definition_text}\n");
        let violations = unreadable_markdown_violations("README.md", &document);
        assert_eq!(violations.len(), 1, "not reported: {label}");
        assert!(
            violations[0].starts_with("README.md line 2:") && violations[0].contains(expected_text),
            "{label}: {violations:?}"
        );
    }
    let readable = "[r]: docs/a.md\n  [s]: <docs/b c.md> \"Title\"\n[^note]: a footnote\n";
    assert_eq!(
        unreadable_markdown_violations("README.md", readable),
        Vec::<String>::new()
    );
}

#[test]
fn an_html_href_or_src_attribute_fails_with_file_and_line() {
    for html_text in [
        "<a href=\"docs/nope.md\">notes</a>",
        "<a HREF=\"docs/nope.md\">notes</a>",
        "<a href = 'docs/nope.md'>notes</a>",
        "<img src=\"docs/nope.png\">",
        "text <img alt=\"x\" src=docs/nope.png>",
        "<a\thref=\"docs/nope.md\">",
    ] {
        let violations =
            unreadable_markdown_violations("README.md", &format!("intro\n{html_text}\n"));
        assert_eq!(violations.len(), 1, "not reported: {html_text}");
        assert!(
            violations[0].starts_with("README.md line 2: an HTML ")
                && violations[0].contains("Write a markdown link"),
            "{html_text}: {violations:?}"
        );
    }
    for readable in [
        "the href attribute is not read",
        "\x60<a href=\"x\">\x60 is shown as code",
        "a source = value and a hrefs = list",
        "resource=1 and xsrc=2",
    ] {
        assert!(
            unreadable_markdown_violations("README.md", readable).is_empty(),
            "reported: {readable}"
        );
    }
}
