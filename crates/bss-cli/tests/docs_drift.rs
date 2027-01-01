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

const WORKSPACE_LINTS_TABLE_NAME: &str = "workspace.lints";
const LINTS_TABLE_NAME: &str = "lints";
const CRATES_DIRECTORY_PATH: &str = "crates";
const MEMBER_CARGO_TOML_FILE_NAME: &str = "Cargo.toml";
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
const HTML_TAG_START: char = '<';
const HTML_TAG_END: char = '>';
const HTML_CLOSING_TAG_MARKER: char = '/';
const HTML_SELF_CLOSING_TAG_END: &str = "/>";
const MINIMUM_INDENTED_CODE_SPACES: usize = 4;
const ESCAPING_BACKSLASH: char = '\\';
const ESCAPED_CHARACTERS_THE_READERS_DO_NOT_KNOW: [char; 5] =
    [CODE_SPAN_DELIMITER, '[', ']', '(', ')'];
const IMAGE_MARKER: char = '!';
const LINK_TEXT_START: char = '[';
const LINK_TEXT_END: char = ']';
const PARAGRAPH_BREAK: &str = "\n\n";
const HIDDEN_NAME_PREFIX: char = '.';
const EDITOR_BACKUP_NAME_SUFFIX: char = '~';
const LINE_FEED: char = '\n';
const FIRST_PRINTABLE_ASCII_CHARACTER: char = ' ';
const LAST_PRINTABLE_ASCII_CHARACTER: char = '~';
const HTML_ENTITY_START: char = '&';
const HTML_ENTITY_END: char = ';';
const HTML_NUMERIC_ENTITY_PREFIX: char = '#';
const HTML_HEXADECIMAL_ENTITY_PREFIXES: [char; 2] = ['x', 'X'];
const MAXIMUM_HTML_ENTITY_NAME_LENGTH: usize = 32;

// The non-ASCII characters the checked documents use today. Anything else, invisible or
// look-alike, fails gate 4 instead of being removed by the claim matcher. A letter added here
// also needs its ASCII fold in ASCII_FOLDS_OF_ALLOWED_LETTERS below.
const ALLOWED_NON_ASCII_CHARACTERS: &[char] = &[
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
// The claim matcher reads each allowed letter as its ASCII fold, so an accented look-alike of a
// banned word ("sta" with an acute accent) is still caught.
const ASCII_FOLDS_OF_ALLOWED_LETTERS: &[(char, char)] = &[
    ('\u{00C1}', 'A'),
    ('\u{00E1}', 'a'),
    ('\u{00ED}', 'i'),
    ('\u{00E9}', 'e'),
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
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates dir")
        .parent()
        .expect("workspace root")
        .join(relative_path)
}

fn read_repository_text(relative_path: &str) -> String {
    std::fs::read_to_string(repository_file(relative_path))
        .unwrap_or_else(|error| panic!("cannot read {relative_path}: {error}"))
}

// Names that start with a dot (.DS_Store, .git) or end with a tilde (editor backups) are local
// artifacts that an untracked checkout may hold; no walk reads them.
fn is_ignored_directory_entry_name(entry_name: &str) -> bool {
    entry_name.starts_with(HIDDEN_NAME_PREFIX) || entry_name.ends_with(EDITOR_BACKUP_NAME_SUFFIX)
}

/// Every file under the directory, whatever its extension, as sorted paths relative to it, without
/// the names that `is_ignored_directory_entry_name` skips.
fn list_files_under(root_directory: &Path) -> Vec<String> {
    let mut found_files: Vec<String> = Vec::new();
    let mut pending_directories: Vec<(PathBuf, String)> =
        vec![(root_directory.to_path_buf(), String::new())];
    while let Some((directory, relative_prefix)) = pending_directories.pop() {
        let entries = std::fs::read_dir(&directory)
            .unwrap_or_else(|error| panic!("cannot read {}: {error}", directory.display()));
        for entry in entries.filter_map(Result::ok) {
            let entry_name = entry.file_name().to_string_lossy().to_string();
            if is_ignored_directory_entry_name(&entry_name) {
                continue;
            }
            let relative_path = format!("{relative_prefix}{entry_name}");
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
    let second_end_only = format!("{single_pair}\n{README_END_MARKER}\n");
    assert!(!has_exactly_one_marker_pair(&second_end_only));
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

/// A table header whose name is workspace.lints or starts with workspace.lints., spaces inside
/// the brackets included. Member [lints] headers are intentionally not matched here.
fn is_lints_table_header(line: &str) -> bool {
    line.trim().strip_prefix('[').is_some_and(|after_bracket| {
        after_bracket
            .trim_start()
            .strip_prefix(WORKSPACE_LINTS_TABLE_NAME)
            .is_some_and(|rest| {
                rest.starts_with('.')
                    || rest.starts_with(']')
                    || rest.starts_with(char::is_whitespace)
            })
    })
}

fn is_member_lints_table_header(line: &str) -> bool {
    line.trim()
        .strip_prefix('[')
        .and_then(|after_bracket| after_bracket.strip_suffix(']'))
        .is_some_and(|inner| inner.trim() == LINTS_TABLE_NAME)
}

fn is_member_lints_override_header(line: &str) -> bool {
    line.trim()
        .strip_prefix('[')
        .and_then(|after_bracket| after_bracket.strip_suffix(']'))
        .is_some_and(|inner| {
            inner
                .trim()
                .strip_prefix(LINTS_TABLE_NAME)
                .is_some_and(|rest| rest.starts_with('.'))
        })
}

fn has_workspace_lints_inheritance(cargo_text: &str) -> bool {
    let mut is_inside_lints_table = false;
    let mut found_workspace_true = false;
    let mut has_override_or_extra_key = false;
    for raw_line in cargo_text.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') {
            if is_member_lints_override_header(line) {
                has_override_or_extra_key = true;
            }
            is_inside_lints_table = is_member_lints_table_header(line);
            continue;
        }
        if is_inside_lints_table {
            if let Some((key, value)) = line.split_once('=') {
                if key.trim() == "workspace" && value.trim() == "true" {
                    found_workspace_true = true;
                } else {
                    has_override_or_extra_key = true;
                }
            } else {
                has_override_or_extra_key = true;
            }
        }
    }
    found_workspace_true && !has_override_or_extra_key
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

#[derive(Debug)]
struct OutsideFenceLine<'a> {
    line_number: usize,
    text: &'a str,
    is_fence_opener: bool,
}

/// The lines outside fenced code, with their 1-based line numbers, and the lines that open a
/// fence. An unclosed fence runs to the end of the text, as in `CommonMark`.
fn lines_outside_fences(markdown_text: &str) -> Vec<OutsideFenceLine<'_>> {
    let mut open_fence: Option<FenceLine<'_>> = None;
    let mut outside_lines: Vec<OutsideFenceLine<'_>> = Vec::new();
    for (line_index, line) in markdown_text.lines().enumerate() {
        match open_fence.as_ref().map(|fence| closes_fence(line, fence)) {
            None => {
                open_fence = parse_fence_line(line);
                outside_lines.push(OutsideFenceLine {
                    line_number: line_index + 1,
                    text: line,
                    is_fence_opener: open_fence.is_some(),
                });
            }
            Some(true) => open_fence = None,
            Some(false) => {}
        }
    }
    outside_lines
}

/// The lines outside fenced code with their 1-based line numbers, so a link or a link-shaped
/// call shown as code is not read.
fn unfenced_lines(markdown_text: &str) -> Vec<(usize, &str)> {
    lines_outside_fences(markdown_text)
        .into_iter()
        .filter(|outside_line| !outside_line.is_fence_opener)
        .map(|outside_line| (outside_line.line_number, outside_line.text))
        .collect()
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
        "{CARGO_TOML_PATH} has no [workspace.lints.*] tables; the gate would pass on nothing. Restore the lint tables."
    );
    for document_path in LINT_QUOTING_DOCUMENT_PATHS {
        let document_text = read_repository_text(document_path);
        // Gate 8 reports a form the readers cannot read; one cause gives one message.
        if has_unreadable_form(document_path, &document_text) {
            continue;
        }
        assert!(
            !extract_lint_blocks(&document_text).is_empty(),
            "{document_path} has no toml block with [workspace.lints.*] tables. Quote the lint tables of \
             {CARGO_TOML_PATH} in a toml code block in {document_path}."
        );
    }
    for document_path in shipped_document_paths() {
        let document_text = read_repository_text(&document_path);
        if has_unreadable_form(&document_path, &document_text) {
            continue;
        }
        for document_lines in extract_lint_blocks(&document_text) {
            assert!(
                cargo_lines == document_lines,
                "DRIFT: a lints block in {document_path} differs from the [workspace.lints.*] tables in {CARGO_TOML_PATH}.\n\
                 {CARGO_TOML_PATH}: {cargo_lines:?}\n{document_path}: {document_lines:?}\n\
                 Copy the [workspace.lints.*] tables of {CARGO_TOML_PATH} verbatim into that toml block in {document_path}. \
                 If the lint change was not intended, revert {CARGO_TOML_PATH} instead."
            );
        }
    }
}

#[test]
fn every_workspace_member_inherits_workspace_lints() {
    let crates_directory = repository_file(CRATES_DIRECTORY_PATH);
    let entries = std::fs::read_dir(&crates_directory)
        .unwrap_or_else(|error| panic!("cannot read {CRATES_DIRECTORY_PATH}: {error}"));
    let mut member_directories: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|entry| {
            let name = entry.file_name().to_string_lossy().to_string();
            !is_ignored_directory_entry_name(&name) && entry.path().is_dir()
        })
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .collect();
    member_directories.sort();
    assert!(
        !member_directories.is_empty(),
        "{CRATES_DIRECTORY_PATH} has no workspace member crates; the gate would pass on nothing."
    );
    for member_directory in member_directories {
        let relative_manifest =
            format!("{CRATES_DIRECTORY_PATH}/{member_directory}/{MEMBER_CARGO_TOML_FILE_NAME}");
        let manifest_text = read_repository_text(&relative_manifest);
        assert!(
            has_workspace_lints_inheritance(&manifest_text),
            "DRIFT: {relative_manifest} must declare `[lints]` with `workspace = true` (and no `[lints.*]` overrides) \
             so every workspace crate inherits unsafe_code = \"forbid\" and the clippy tables from {CARGO_TOML_PATH}."
        );
    }
}

#[test]
fn member_lint_inheritance_checker_rejects_missing_false_or_overridden_lints() {
    assert!(has_workspace_lints_inheritance(
        "[package]\nname = \"x\"\n\n[lints]\nworkspace = true\n"
    ));
    assert!(has_workspace_lints_inheritance(
        "[package]\nname = \"x\"\n[ lints ] # comment\nworkspace = true # inherit\n"
    ));
    for non_inheriting in [
        "[package]\nname = \"x\"\n",
        "[package]\nname = \"x\"\n[lints]\nworkspace = false\n",
        "[package]\nname = \"x\"\n[lints]\nworkspace = true\nunsafe_code = \"allow\"\n",
        "[package]\nname = \"x\"\n[lints]\nworkspace = true\n[lints.rust]\nunsafe_code = \"allow\"\n",
        "[package]\nname = \"x\"\n[lints.rust]\nunsafe_code = \"forbid\"\n",
    ] {
        assert!(
            !has_workspace_lints_inheritance(non_inheriting),
            "accepted non-inheriting manifest: {non_inheriting:?}"
        );
    }
}

#[test]
fn lint_block_extraction_sees_every_block_indented_fences_and_partial_blocks() {
    let document = "intro\n\
        \x60\x60\x60toml\n[package]\nname = \"x\"\n\x60\x60\x60\n\
        \x60\x60\x60toml\n[lints]\nworkspace = true\n\x60\x60\x60\n\
        \x60\x60\x60toml\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n\x60\x60\x60\n\
        - item\n  \x60\x60\x60toml\n  [workspace.lints.clippy]\n  pedantic = \"allow\"\n  \x60\x60\x60\n\
        \x60\x60\x60toml\n[workspace.lints.rust]\ndead_code = \"allow\"\n";
    let blocks = extract_lint_blocks(document);
    assert_eq!(
        blocks,
        vec![
            vec![
                "[workspace.lints.rust]".to_string(),
                "unsafe_code = \"forbid\"".to_string()
            ],
            vec![
                "[workspace.lints.clippy]".to_string(),
                "pedantic = \"allow\"".to_string()
            ],
            vec![
                "[workspace.lints.rust]".to_string(),
                "dead_code = \"allow\"".to_string()
            ],
        ]
    );
}

#[test]
fn lint_block_extraction_reads_spaced_headers_and_comma_info_strings() {
    let spaced_header =
        "\x60\x60\x60toml\n[ workspace.lints.rust ]\nunsafe_code = \"allow\"\n\x60\x60\x60\n";
    assert_eq!(
        extract_lint_blocks(spaced_header),
        vec![vec![
            "[ workspace.lints.rust ]".to_string(),
            "unsafe_code = \"allow\"".to_string(),
        ]]
    );
    let block = "[workspace.lints.rust]\nunsafe_code = \"allow\"\n";
    for read_info_string in [
        "toml,ignore",
        "TOML,ignore",
        "toml ,ignore",
        "toml\tignore",
        ",toml",
        " ,toml,",
    ] {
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
fn a_lints_table_header_starts_with_the_lints_name() {
    for header in [
        "[workspace.lints]",
        "[workspace.lints.rust]",
        "[ workspace.lints.clippy ]",
        "  [workspace.lints.rust]  ",
    ] {
        assert!(is_lints_table_header(header), "not read: {header}");
    }
    for other_header in [
        "[package.metadata.lints]",
        "[dependencies]",
        "[lints]",
        "[lints.rust]",
        "workspace.lints.rust",
        "[package]",
    ] {
        assert!(
            !is_lints_table_header(other_header),
            "read as a lints table: {other_header}"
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
    assert_eq!(parse_fence_line("\x60\x60toml"), None);
    assert_eq!(parse_fence_line("~~toml"), None);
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
                "DRIFT: {README_PATH} documents --{} for run but crates/bss-cli/src/presentation/cli.rs has no such option. \
                 Remove or rename the line in {README_PATH}.",
                option_line.long_flag
            )
        });
        if option_line.is_instance_default || option_line.stated_default.is_none() {
            assert!(
                clap_default.is_none(),
                "DRIFT: --{} has the clap default {clap_default:?} but {README_PATH} says it has none \
                 (instance value or unlimited). Write (default: <value>) on that line in {README_PATH}, \
                 or remove default_value from crates/bss-cli/src/presentation/cli.rs.",
                option_line.long_flag
            );
        } else {
            assert_eq!(
                clap_default, option_line.stated_default,
                "DRIFT: default of --{} differs between crates/bss-cli/src/presentation/cli.rs (left) and {README_PATH} \
                 (right). Update the (default: ...) text of that option in {README_PATH}, or revert the \
                 default_value in crates/bss-cli/src/presentation/cli.rs.",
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
    let heading_boundary = format!(
        "{README_OPTIONS_HEADING}\n- \x60--seed <N>\x60: x (default: 42).\n## Next\n- \x60--method <M>\x60: y\n"
    );
    assert_eq!(readme_run_option_lines(&heading_boundary).len(), 1);
}

#[test]
fn the_options_section_starts_only_at_the_exact_heading_line() {
    let decoy_before_the_heading = format!(
        "Options are listed below.\n- \x60--decoy\x60: x\n{README_OPTIONS_HEADING}\n- \x60--seed <N>\x60: seed (default: 42).\n"
    );
    let flags: Vec<String> = readme_run_option_lines(&decoy_before_the_heading)
        .into_iter()
        .map(|option_line| option_line.long_flag)
        .collect();
    assert_eq!(flags, vec!["seed"]);
    let heading_with_extra_text =
        format!("{README_OPTIONS_HEADING} more\n- \x60--seed <N>\x60: x\n");
    assert_eq!(
        readme_run_option_lines(&heading_with_extra_text),
        Vec::<ReadmeOptionLine>::new()
    );
}

#[test]
fn only_a_default_that_starts_with_the_instance_wording_is_an_instance_default() {
    let instance_line = parse_readme_option_line(
        "- \x60--clusters <K>\x60: count (default: the instance's own K).",
    )
    .expect("an option line");
    assert!(instance_line.is_instance_default);
    for default_text in ["three", "theme", "42", "not the instance"] {
        let line = parse_readme_option_line(&format!(
            "- \x60--seed <N>\x60: seed (default: {default_text})."
        ))
        .expect("an option line");
        assert!(
            !line.is_instance_default,
            "read as an instance default: {default_text}"
        );
        assert_eq!(line.stated_default.as_deref(), Some(default_text));
    }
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

fn fold_to_ascii(character: char) -> char {
    ASCII_FOLDS_OF_ALLOWED_LETTERS
        .iter()
        .find(|(letter, _)| *letter == character)
        .map_or(character, |(_, ascii_fold)| *ascii_fold)
}

/// Each allowed accented letter read as its ASCII fold, lowercase, hyphens, underscores, en and em
/// dashes as spaces, emphasis asterisks removed, whitespace runs collapsed: "40x-faster", "State-of-the-Art", "state of the **art**" and a phrase
/// wrapped over two lines match the same way as the plain spelling. Every non-ASCII character
/// that is not on the allow-list never gets here: gate 4 rejects it before matching.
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
        .map(fold_to_ascii)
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

/// Every help text of the command tree: about and long about, before and after help in both
/// forms, and the help and long help of every argument.
fn collect_clap_help_texts(command: &clap::Command, collected_texts: &mut Vec<(String, String)>) {
    let command_name = command.get_name();
    let command_help_texts = [
        command.get_about(),
        command.get_long_about(),
        command.get_before_help(),
        command.get_before_long_help(),
        command.get_after_help(),
        command.get_after_long_help(),
    ];
    for help_text in command_help_texts.into_iter().flatten() {
        collected_texts.push((
            format!("clap help of {command_name}"),
            help_text.to_string(),
        ));
    }
    for argument in command.get_arguments() {
        for help_text in [argument.get_help(), argument.get_long_help()]
            .into_iter()
            .flatten()
        {
            collected_texts.push((
                format!(
                    "clap help of the argument {} of {command_name}",
                    argument.get_id()
                ),
                help_text.to_string(),
            ));
        }
    }
    for subcommand in command.get_subcommands() {
        collect_clap_help_texts(subcommand, collected_texts);
    }
}

/// Printable ASCII, the line feed and the allow-list. A tab, a carriage return and every other
/// control character fail, because no checked document needs them and the claim matcher
/// cannot see them.
fn is_allowed_character(character: char) -> bool {
    character == LINE_FEED
        || (FIRST_PRINTABLE_ASCII_CHARACTER..=LAST_PRINTABLE_ASCII_CHARACTER).contains(&character)
        || ALLOWED_NON_ASCII_CHARACTERS.contains(&character)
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
    for (line_index, line) in text.split(LINE_FEED).enumerate() {
        for character in line
            .chars()
            .filter(|candidate| !is_allowed_character(*candidate))
        {
            violations.push(format!(
                "{source} line {}: the character U+{:04X} is not allowed. Write it in printable ASCII (spaces, not a tab; a line feed, not a carriage return), or add it to \
                 ALLOWED_NON_ASCII_CHARACTERS (a letter also needs its fold in ASCII_FOLDS_OF_ALLOWED_LETTERS) in tests/docs_drift.rs in the same pull request",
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

fn crate_description_problem(description_text: &str) -> Option<String> {
    description_text.trim().is_empty().then(|| {
        format!("{CARGO_TOML_PATH} has an empty description; the gate would pass on nothing. Restore the description.")
    })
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
    assert_eq!(crate_description_problem(CRATE_DESCRIPTION), None);
    let texts = crate_and_help_texts();
    assert!(
        texts.len() > 2,
        "the clap help texts were not found; the gate would pass on nothing. Check crates/bss-cli/src/presentation/cli.rs."
    );
    for (source, text) in texts {
        let claims = find_unmeasured_claims(&text);
        assert!(
            claims.is_empty(),
            "UNMEASURED CLAIM in the {source}: {claims:?}. Reword it in {CARGO_TOML_PATH} or \
             crates/bss-cli/src/presentation/cli.rs; speed and quality claims must come from benchmarks/paper-grid.json."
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
        "It is 40x quicker than the paper.",
        "a subsecond solver",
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
        "SOTAss is not a word here",
        "sotasx is not a word here",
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
    // U+0436 is a Cyrillic letter that no fold touches, so it must count as a word character.
    assert_eq!(
        find_unmeasured_claims("l\u{0436}sota and \u{0436}sota"),
        Vec::<String>::new()
    );
    assert_eq!(find_unmeasured_claims("sota\u{0436}"), Vec::<String>::new());
    assert_eq!(
        find_unmeasured_claims("sota\u{0436}.sota."),
        vec!["sota".to_string()]
    );
    assert_eq!(
        find_unmeasured_claims("l\u{00E9}sota and \u{00E1}sota and sota\u{00E9}"),
        Vec::<String>::new()
    );
}

#[test]
fn an_accented_look_alike_of_an_allowed_letter_is_read_as_its_ascii_fold() {
    for claim in [
        "A st\u{00E1}te of the \u{00E1}rt engine.",
        "It is 40x f\u{00E1}ster than the paper.",
        "A SOT\u{00C1} engine.",
        "A SOTA \u{00E9}ngine.",
        "It runs subs\u{00E9}cond.",
        "a 40x qu\u{00ED}cker run",
    ] {
        assert!(
            !find_unmeasured_claims(claim).is_empty(),
            "matcher missed: {claim:?}"
        );
    }
    for (letter, ascii_fold) in ASCII_FOLDS_OF_ALLOWED_LETTERS {
        assert_eq!(fold_to_ascii(*letter), *ascii_fold);
    }
    assert_eq!(fold_to_ascii('z'), 'z');
}

#[test]
fn every_allowed_letter_has_an_ascii_fold_and_every_fold_names_an_allowed_letter() {
    for character in ALLOWED_NON_ASCII_CHARACTERS {
        if character.is_alphabetic() {
            let has_fold = ASCII_FOLDS_OF_ALLOWED_LETTERS
                .iter()
                .any(|(letter, ascii_fold)| {
                    letter == character && ascii_fold.is_ascii_alphabetic()
                });
            assert!(
                has_fold,
                "U+{:04X} is an allowed letter without an ASCII fold. Add (letter, ASCII letter) to ASCII_FOLDS_OF_ALLOWED_LETTERS in tests/docs_drift.rs",
                u32::from(*character)
            );
        }
    }
    for (letter, _) in ASCII_FOLDS_OF_ALLOWED_LETTERS {
        assert!(
            ALLOWED_NON_ASCII_CHARACTERS.contains(letter),
            "U+{:04X} has a fold but is not allowed. Remove the fold or add the letter to ALLOWED_NON_ASCII_CHARACTERS",
            u32::from(*letter)
        );
    }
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
        ("delete", '\u{007F}'),
        ("backspace", '\u{0008}'),
        ("escape", '\u{001B}'),
        ("vertical tab", '\u{000B}'),
        ("form feed", '\u{000C}'),
        ("tab", '\t'),
        ("carriage return", '\r'),
        ("null", '\u{0000}'),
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
            u32::from(*character)
        );
    }
    assert_eq!(
        text_form_violations("README.md", "~ \"quotes\" and ASCII only\nsecond line\n"),
        Vec::<String>::new()
    );
    for allowed_ascii in [' ', '~', '\n', 'a', '0'] {
        assert!(is_allowed_character(allowed_ascii));
    }
    for rejected_ascii in ['\u{001F}', '\u{007F}', '\t', '\r'] {
        assert!(!is_allowed_character(rejected_ascii));
    }
}

#[test]
fn a_control_character_inside_a_banned_word_fails_with_file_and_line() {
    for text in [
        "A SO\u{007F}TA engine.",
        "It is 40\u{0008}x faster.",
        "a\r\nb\r\n",
    ] {
        let violations = text_form_violations("README.md", &format!("first\n{text}"));
        assert!(
            !violations.is_empty() && violations[0].starts_with("README.md line 2:"),
            "not rejected: {text:?}: {violations:?}"
        );
    }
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
        "one half &frac12; here",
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
        "&#x;",
        "&#X;",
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

#[test]
fn every_help_text_of_the_command_tree_is_collected() {
    let command = clap::Command::new("root")
        .about("root-about")
        .long_about("root-long-about")
        .before_help("root-before")
        .before_long_help("root-before-long")
        .after_help("root-after")
        .after_long_help("root-after-long")
        .arg(
            clap::Arg::new("flag")
                .long("flag")
                .help("flag-help")
                .long_help("flag-long-help"),
        )
        .subcommand(
            clap::Command::new("child")
                .about("child-about")
                .long_about("child-long-about")
                .after_help("child-after")
                .arg(clap::Arg::new("deep").long("deep").help("deep-help")),
        );
    let mut collected_texts: Vec<(String, String)> = Vec::new();
    collect_clap_help_texts(&command, &mut collected_texts);
    let texts: Vec<&str> = collected_texts
        .iter()
        .map(|(_, text)| text.as_str())
        .collect();
    for expected_text in [
        "root-about",
        "root-long-about",
        "root-before",
        "root-before-long",
        "root-after",
        "root-after-long",
        "flag-help",
        "flag-long-help",
        "child-about",
        "child-long-about",
        "child-after",
        "deep-help",
    ] {
        assert!(
            texts.contains(&expected_text),
            "not collected: {expected_text}"
        );
    }
    assert_eq!(texts.len(), 12);
}

#[test]
fn an_empty_crate_description_is_a_problem() {
    for empty_description in ["", "   ", "\n"] {
        assert!(
            crate_description_problem(empty_description).is_some(),
            "accepted: {empty_description:?}"
        );
    }
    assert_eq!(crate_description_problem("A description."), None);
}

#[test]
fn the_shipped_document_list_holds_each_root_document_and_the_lint_documents_are_shipped() {
    let document_paths = shipped_document_paths_with(&[]);
    for root_document in [
        "README.md",
        "ARCHITECTURE.md",
        "AGENTS.md",
        "CONTRIBUTING.md",
        "CONTEXT.md",
        ".github/pull_request_template.md",
    ] {
        assert!(
            document_paths.iter().any(|path| path == root_document),
            "the shipped-document list does not hold {root_document}"
        );
    }
    for lint_document in ["AGENTS.md", "CONTRIBUTING.md"] {
        assert!(
            LINT_QUOTING_DOCUMENT_PATHS.contains(&lint_document),
            "{lint_document} is not required to quote the lint tables"
        );
    }
}

#[test]
fn every_markdown_file_in_the_repository_root_is_a_shipped_document() {
    let root_markdown_files: Vec<String> = std::fs::read_dir(repository_file(""))
        .expect("read the repository root")
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_file())
        .map(|entry| entry.file_name().to_string_lossy().to_string())
        .filter(|file_name| {
            !is_ignored_directory_entry_name(file_name)
                && Path::new(file_name)
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
        })
        .collect();
    assert_ne!(root_markdown_files, Vec::<String>::new());
    let document_paths = shipped_document_paths_with(&[]);
    for root_file in root_markdown_files {
        assert!(
            document_paths.contains(&root_file),
            "{root_file} is a document in the repository root that no gate reads. Add it to SHIPPED_ROOT_DOCUMENT_PATHS in tests/docs_drift.rs"
        );
    }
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
    let adr_path = Path::new(ADR_DIRECTORY_PATH).join(adr_relative_path);
    extract_counted_link_targets(architecture_text)
        .iter()
        .any(|link_target| {
            resolve_relative_link(ARCHITECTURE_PATH, link_target).as_deref()
                == Some(adr_path.as_path())
        })
}

#[test]
fn every_adr_is_linked_from_architecture() {
    let architecture_text = read_repository_text(ARCHITECTURE_PATH);
    // A form the readers cannot read fails gate 8 with its own message; a second message about
    // links that the form hides would send the reader to the wrong place.
    if has_unreadable_form(ARCHITECTURE_PATH, &architecture_text) {
        return;
    }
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
             {ARCHITECTURE_PATH}; an image, a link without text, a definition that no reference uses and a link inside an HTML comment do not count."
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
    std::fs::write(scratch_directory.join(".DS_Store"), [0_u8, 159, 146, 150])
        .expect("write a hidden file");
    std::fs::write(scratch_directory.join("0003-c.md~"), "d").expect("write a backup file");
    std::fs::create_dir_all(scratch_directory.join(".hidden")).expect("create a hidden directory");
    std::fs::write(scratch_directory.join(".hidden").join("0004-d.md"), "e")
        .expect("write a file in a hidden directory");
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

#[test]
fn adr_link_check_needs_the_same_letter_case() {
    assert!(links_to_adr("[ADR](docs/adr/0001-a.md)", "0001-a.md"));
    assert!(!links_to_adr("[ADR](docs/adr/0001-A.md)", "0001-a.md"));
    assert!(!links_to_adr("[ADR](Docs/adr/0001-a.md)", "0001-a.md"));
}

#[test]
fn adr_link_check_counts_only_visible_links_with_text() {
    for (label, hidden_form) in [
        ("an image", "![ADR](docs/adr/0001-a.md)"),
        ("a link without text", "[](docs/adr/0001-a.md)"),
        ("a link with blank text", "[ ](docs/adr/0001-a.md)"),
        ("an unused definition", "[a]: docs/adr/0001-a.md"),
        (
            "a definition used by an image",
            "![x][a]\n\n[a]: docs/adr/0001-a.md",
        ),
        (
            "a definition used with empty text",
            "[][a]\n\n[a]: docs/adr/0001-a.md",
        ),
        (
            "a definition used only by an inline link",
            "[a](other.md)\n\n[a]: docs/adr/0001-a.md",
        ),
        (
            "a definition used as the text of another reference",
            "[a][b]\n\n[a]: docs/adr/0001-a.md",
        ),
    ] {
        assert!(
            !links_to_adr(hidden_form, "0001-a.md"),
            "counted as a visible link: {label}"
        );
    }
    for (label, visible_form) in [
        (
            "a full reference",
            "see [the ADR][a]\n\n[a]: docs/adr/0001-a.md",
        ),
        (
            "a collapsed reference",
            "see [a][]\n\n[a]: docs/adr/0001-a.md",
        ),
        ("a shortcut reference", "see [a]\n\n[a]: docs/adr/0001-a.md"),
        (
            "a reference in other letter case",
            "see [A]\n\n[a]: docs/adr/0001-a.md",
        ),
        (
            "a link around an image",
            "[![x](img.png)](docs/adr/0001-a.md)",
        ),
    ] {
        assert!(
            links_to_adr(visible_form, "0001-a.md"),
            "not counted: {label}"
        );
    }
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
// Every action the workflow may use, tag included. A new action or a new tag is added here in the
// same pull request as the workflow and the description, after reading what the action does.
const ALLOWED_ACTION_REFERENCES: [&str; 3] = [
    "actions/checkout@v4",
    "dtolnay/rust-toolchain@stable",
    "Swatinem/rust-cache@v2",
];
const CI_CHANGE_INSTRUCTION: &str = "a CI change must edit .github/workflows/ci.yml and CI_WORKFLOW_DESCRIPTION in tests/docs_drift.rs in the same pull request (and ALLOWED_ACTION_REFERENCES for a new action) and explain it in the pull request's Guard rails section";
const END_OF_FILE_PLACEHOLDER: &str = "<end of file>";
const RUN_COMMAND_REQUIRED_PREFIX: &str = "cargo ";
const RUN_COMMAND_FORBIDDEN_CHARACTERS: [char; 7] =
    [';', '&', '|', '>', '<', '$', CODE_SPAN_DELIMITER];
const NAME_FORBIDDEN_CHARACTERS: [char; 9] =
    [':', '#', '"', '\'', '{', '}', '[', ']', CODE_SPAN_DELIMITER];
const TOKEN_EXTRA_ALLOWED_CHARACTERS: [char; 4] = ['-', '_', '.', '/'];
const COMPONENT_LIST_EXTRA_CHARACTERS: [char; 2] = [',', ' '];
const WORKFLOW_FILE_EXTENSIONS: [&str; 2] = [".yml", ".yaml"];
const FORMAT_COMMAND_PREFIX: &str = "cargo fmt";
const CHECK_COMMAND_PREFIX: &str = "cargo check";
const TEST_COMMAND_PREFIX: &str = "cargo test";
const CLIPPY_COMMAND_PREFIX: &str = "cargo clippy";
const BUILD_COMMAND_PREFIX: &str = "cargo build";

#[derive(Debug, Clone, Copy)]
enum WorkflowStepAction {
    UseAction {
        action_reference: &'static str,
        with_components: Option<&'static str>,
    },
    RunCommand {
        command: &'static str,
    },
}

#[derive(Debug, Clone, Copy)]
struct WorkflowStep {
    step_name: &'static str,
    action: WorkflowStepAction,
}

#[derive(Debug, Clone, Copy)]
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

fn non_printable_character_of(text: &str) -> Option<char> {
    text.chars().find(|character| {
        !(FIRST_PRINTABLE_ASCII_CHARACTER..=LAST_PRINTABLE_ASCII_CHARACTER).contains(character)
    })
}

fn non_printable_problem_of(text: &str) -> Option<String> {
    non_printable_character_of(text).map(|character| {
        format!(
            "holds the character U+{:04X}; only printable ASCII on one line is allowed",
            u32::from(character)
        )
    })
}

fn name_field_problem(value: &str) -> Option<String> {
    if let Some(problem) = non_printable_problem_of(value) {
        return Some(problem);
    }
    if let Some(character) = value
        .chars()
        .find(|candidate| NAME_FORBIDDEN_CHARACTERS.contains(candidate))
    {
        return Some(format!(
            "holds {character:?}; a name holds no colon, hash, quote, brace, bracket or backtick"
        ));
    }
    (!value.starts_with(|first: char| first.is_ascii_alphanumeric()))
        .then(|| "must start with a letter or a digit".to_string())
}

fn token_field_problem(value: &str, extra_allowed_characters: &[char]) -> Option<String> {
    if value.is_empty() {
        return Some("is empty".to_string());
    }
    value
        .chars()
        .find(|character| {
            !(character.is_ascii_alphanumeric()
                || TOKEN_EXTRA_ALLOWED_CHARACTERS.contains(character)
                || extra_allowed_characters.contains(character))
        })
        .map(|character| {
            format!("holds {character:?}; only letters, digits and - _ . / are allowed here")
        })
}

fn action_reference_problem(value: &str, allowed_references: &[&str]) -> Option<String> {
    (!allowed_references.contains(&value)).then(|| {
        format!(
            "is not one of ALLOWED_ACTION_REFERENCES {allowed_references:?}; add the reference to that list in the same pull request after reading what the action does"
        )
    })
}

fn run_command_problem(value: &str) -> Option<String> {
    if let Some(problem) = non_printable_problem_of(value) {
        return Some(problem);
    }
    if !value.starts_with(RUN_COMMAND_REQUIRED_PREFIX) {
        return Some(format!(
            "must start with {RUN_COMMAND_REQUIRED_PREFIX:?}; the workflow runs cargo commands only"
        ));
    }
    value
        .chars()
        .find(|character| RUN_COMMAND_FORBIDDEN_CHARACTERS.contains(character))
        .map(|character| {
            format!("holds {character:?}; a run command chains, redirects or substitutes nothing")
        })
}

fn workflow_step_checks(
    step: &WorkflowStep,
    allowed_references: &[&str],
) -> Vec<(String, Option<String>)> {
    let step_label = format!("step {:?}", step.step_name);
    let mut checks = vec![(
        format!("{step_label} step_name"),
        name_field_problem(step.step_name),
    )];
    match step.action {
        WorkflowStepAction::UseAction {
            action_reference,
            with_components,
        } => {
            checks.push((
                format!("{step_label} action_reference"),
                action_reference_problem(action_reference, allowed_references),
            ));
            if let Some(components) = with_components {
                checks.push((
                    format!("{step_label} with_components"),
                    token_field_problem(components, &COMPONENT_LIST_EXTRA_CHARACTERS),
                ));
            }
        }
        WorkflowStepAction::RunCommand { command } => {
            checks.push((
                format!("{step_label} command"),
                run_command_problem(command),
            ));
        }
    }
    checks
}

/// One message per field that holds a form the renderer is not meant to carry. The types are
/// plain text, so without this check any field could carry extra YAML on a second line.
fn ci_description_problems(
    description: &CiWorkflowDescription,
    allowed_references: &[&str],
) -> Vec<String> {
    let mut checks: Vec<(String, Option<String>)> = vec![
        (
            "workflow_name".to_string(),
            name_field_problem(description.workflow_name),
        ),
        (
            "job_name".to_string(),
            name_field_problem(description.job_name),
        ),
        (
            "push_branch".to_string(),
            token_field_problem(description.push_branch, &[]),
        ),
        (
            "contents_permission".to_string(),
            token_field_problem(description.contents_permission, &[]),
        ),
        (
            "terminal_color".to_string(),
            token_field_problem(description.terminal_color, &[]),
        ),
        (
            "job_identifier".to_string(),
            token_field_problem(description.job_identifier, &[]),
        ),
        (
            "runner".to_string(),
            token_field_problem(description.runner, &[]),
        ),
    ];
    for step in description.steps {
        checks.extend(workflow_step_checks(step, allowed_references));
    }
    checks
        .into_iter()
        .filter_map(|(field_label, problem)| {
            problem.map(|reason| {
                format!(
                    "GATE WEAKENED: CI_WORKFLOW_DESCRIPTION {field_label} {reason}. Write the field as plain text of the allowed form; a new kind of YAML line needs a new field and a line in render_ci_workflow"
                )
            })
        })
        .collect()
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

fn is_workflow_file_name(file_name: &str) -> bool {
    WORKFLOW_FILE_EXTENSIONS
        .iter()
        .any(|extension| file_name.ends_with(extension))
}

fn ci_directory_problems(file_names: &[String], has_local_actions: bool) -> Vec<String> {
    let workflow_file_names: Vec<&String> = file_names
        .iter()
        .filter(|file_name| is_workflow_file_name(file_name))
        .collect();
    let mut problems: Vec<String> = Vec::new();
    if workflow_file_names != [CI_WORKFLOW_FILE_NAME] {
        problems.push(format!(
            "{CI_WORKFLOW_DIRECTORY_PATH} holds the workflow files {workflow_file_names:?} and must hold exactly [{CI_WORKFLOW_FILE_NAME:?}]. \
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
fn every_field_of_the_ci_description_holds_only_allowed_forms() {
    let problems = ci_description_problems(&CI_WORKFLOW_DESCRIPTION, &ALLOWED_ACTION_REFERENCES);
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn only_ci_yml_is_a_workflow_and_there_is_no_local_action() {
    let file_names = list_files_under(&repository_file(CI_WORKFLOW_DIRECTORY_PATH));
    let has_local_actions = repository_file(LOCAL_ACTIONS_DIRECTORY_PATH).exists();
    let problems = ci_directory_problems(&file_names, has_local_actions);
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
        ("only a yaml file", vec!["ci.yaml"]),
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
fn files_that_are_not_workflows_are_not_counted_as_workflows() {
    for (label, file_names) in [
        ("a disabled copy", vec!["ci.yml", "ci.yml.disabled"]),
        ("a note", vec!["ci.yml", "README.md"]),
        ("a script", vec!["ci.yml", "check.sh"]),
    ] {
        let names: Vec<String> = file_names.into_iter().map(str::to_string).collect();
        assert_eq!(
            ci_directory_problems(&names, false),
            Vec::<String>::new(),
            "counted as a workflow: {label}"
        );
    }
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

// The regression texts below are built from the rendered workflow of a description. Every anchor
// is read from that description, never written out, so a legitimate change made in ci.yml and in
// the description together (a new tag, another runner, a renamed step) leaves them valid.

struct WorkflowAnchors {
    rendered_text: String,
    workflow_name_line: String,
    push_branches_text: String,
    permission_text: String,
    color_env_line: String,
    job_name_line: String,
    job_name_text: String,
    runner_line: String,
    trigger_block: String,
    first_action_reference: String,
    first_action_text: String,
    cache_step_name: String,
    cache_action_text: String,
    components_line: String,
    fmt_command_text: String,
    fmt_step_name_line: String,
    fmt_step_block: String,
    check_step_block: String,
    test_command_text: String,
    test_step_name_line: String,
    clippy_command_text: String,
    clippy_step_name_line: String,
    release_step_block: String,
}

fn command_of_step(step: &WorkflowStep) -> Option<&'static str> {
    match step.action {
        WorkflowStepAction::RunCommand { command } => Some(command),
        WorkflowStepAction::UseAction { .. } => None,
    }
}

fn action_reference_of_step(step: &WorkflowStep) -> Option<&'static str> {
    match step.action {
        WorkflowStepAction::UseAction {
            action_reference, ..
        } => Some(action_reference),
        WorkflowStepAction::RunCommand { .. } => None,
    }
}

fn step_index_running(description: &CiWorkflowDescription, command_prefix: &str) -> usize {
    description
        .steps
        .iter()
        .position(|step| {
            command_of_step(step).is_some_and(|command| command.starts_with(command_prefix))
        })
        .unwrap_or_else(|| panic!("the description has no step that runs {command_prefix:?}"))
}

fn first_action_step_index(description: &CiWorkflowDescription) -> usize {
    description
        .steps
        .iter()
        .position(|step| action_reference_of_step(step).is_some())
        .expect("the description has an action step")
}

fn last_action_step_index(description: &CiWorkflowDescription) -> usize {
    description
        .steps
        .iter()
        .rposition(|step| action_reference_of_step(step).is_some())
        .expect("the description has an action step")
}

fn components_of_description(description: &CiWorkflowDescription) -> &'static str {
    description
        .steps
        .iter()
        .find_map(|step| match step.action {
            WorkflowStepAction::UseAction {
                with_components, ..
            } => with_components,
            WorkflowStepAction::RunCommand { .. } => None,
        })
        .expect("the description has a step with components")
}

fn step_name_line(step: &WorkflowStep) -> String {
    format!("      - name: {}\n", step.step_name)
}

fn workflow_anchors(description: &CiWorkflowDescription) -> WorkflowAnchors {
    let steps = description.steps;
    let first_action_step = &steps[first_action_step_index(description)];
    let cache_step = &steps[last_action_step_index(description)];
    let fmt_step = &steps[step_index_running(description, FORMAT_COMMAND_PREFIX)];
    let check_step = &steps[step_index_running(description, CHECK_COMMAND_PREFIX)];
    let test_step = &steps[step_index_running(description, TEST_COMMAND_PREFIX)];
    let clippy_step = &steps[step_index_running(description, CLIPPY_COMMAND_PREFIX)];
    let release_step = &steps[step_index_running(description, BUILD_COMMAND_PREFIX)];
    let first_action_reference = action_reference_of_step(first_action_step)
        .expect("the first action step has a reference")
        .to_string();
    WorkflowAnchors {
        rendered_text: render_ci_workflow(description),
        workflow_name_line: format!("name: {}\n", description.workflow_name),
        push_branches_text: format!("branches: [ {} ]", description.push_branch),
        permission_text: format!("contents: {}", description.contents_permission),
        color_env_line: format!("  CARGO_TERM_COLOR: {}", description.terminal_color),
        job_name_line: format!("    name: {}\n", description.job_name),
        job_name_text: format!("name: {}", description.job_name),
        runner_line: format!("    runs-on: {}\n", description.runner),
        trigger_block: format!(
            "on:\n  push:\n    branches: [ {} ]\n  pull_request:\n",
            description.push_branch
        ),
        first_action_text: format!("uses: {first_action_reference}"),
        first_action_reference,
        cache_step_name: cache_step.step_name.to_string(),
        cache_action_text: format!(
            "uses: {}",
            action_reference_of_step(cache_step).expect("the cache step has a reference")
        ),
        components_line: format!(
            "          components: {}",
            components_of_description(description)
        ),
        fmt_command_text: format!(
            "run: {}",
            command_of_step(fmt_step).expect("the format step runs a command")
        ),
        fmt_step_name_line: step_name_line(fmt_step),
        fmt_step_block: render_workflow_step(fmt_step),
        check_step_block: render_workflow_step(check_step),
        test_command_text: format!(
            "run: {}",
            command_of_step(test_step).expect("the test step runs a command")
        ),
        test_step_name_line: step_name_line(test_step),
        clippy_command_text: format!(
            "run: {}",
            command_of_step(clippy_step).expect("the clippy step runs a command")
        ),
        clippy_step_name_line: step_name_line(clippy_step),
        release_step_block: format!("\n\n{}", render_workflow_step(release_step)),
    }
}

impl WorkflowAnchors {
    fn with(&self, replaced_text: &str, replacement_text: &str) -> String {
        assert_eq!(
            self.rendered_text.matches(replaced_text).count(),
            1,
            "tests/docs_drift.rs: a regression input replaces {replaced_text:?}, which must occur exactly once in the workflow rendered from CI_WORKFLOW_DESCRIPTION; change that regression input so that it replaces text that occurs once"
        );
        self.rendered_text
            .replacen(replaced_text, replacement_text, 1)
    }
}

type BadWorkflowTexts = Vec<(&'static str, String)>;

fn weakened_command_workflow_texts(anchors: &WorkflowAnchors) -> BadWorkflowTexts {
    let test_command = &anchors.test_command_text;
    let clippy_command = &anchors.clippy_command_text;
    let fmt_command = &anchors.fmt_command_text;
    let fmt_block = &anchors.fmt_step_block;
    let check_block = &anchors.check_step_block;
    vec![
        (
            "|| true suffix",
            anchors.with(test_command, &format!("{test_command} || true")),
        ),
        (
            "skip flag",
            anchors.with(
                test_command,
                &format!("{test_command} -- --skip docs_drift"),
            ),
        ),
        (
            "--no-run",
            anchors.with(test_command, &format!("{test_command} --no-run")),
        ),
        (
            "clippy allow",
            anchors.with(
                clippy_command,
                &format!("{clippy_command} -A clippy::pedantic"),
            ),
        ),
        (
            "custom shell",
            anchors.with(
                test_command,
                &format!("{test_command}\n        shell: bash -c 'exit 0' {{0}}"),
            ),
        ),
        (
            "block-scalar decoy",
            anchors.with(test_command, &format!("run: |\n          {test_command}")),
        ),
        (
            "removed cargo check",
            anchors.with(&format!("{check_block}\n\n"), ""),
        ),
        (
            "removed release build",
            anchors.with(&anchors.release_step_block, ""),
        ),
        (
            "dash run form",
            anchors.with(
                &format!("        {fmt_command}"),
                &format!("      - {fmt_command}"),
            ),
        ),
        (
            "swapped fmt and check",
            anchors.with(
                &format!("{fmt_block}\n\n{check_block}"),
                &format!("{check_block}\n\n{fmt_block}"),
            ),
        ),
    ]
}

fn weakened_trigger_and_key_workflow_texts(anchors: &WorkflowAnchors) -> BadWorkflowTexts {
    let test_name_line = &anchors.test_step_name_line;
    let runner_line = &anchors.runner_line;
    let color_line = &anchors.color_env_line;
    let name_line = &anchors.workflow_name_line;
    vec![
        (
            "step if: false",
            anchors.with(
                test_name_line,
                &format!("{test_name_line}        if: false\n"),
            ),
        ),
        (
            "job-level if",
            anchors.with(runner_line, &format!("{runner_line}    if: false\n")),
        ),
        (
            "RUSTFLAGS env",
            anchors.with(
                color_line,
                &format!("{color_line}\n  RUSTFLAGS: --cap-lints allow"),
            ),
        ),
        (
            "removed pull_request trigger",
            anchors.with("  pull_request:\n", ""),
        ),
        (
            "pull_request branches filter",
            anchors.with(
                "  pull_request:\n",
                "  pull_request:\n    branches: [ nowhere ]\n",
            ),
        ),
        (
            "paths-ignore",
            anchors.with(
                "  pull_request:\n",
                "  pull_request:\n    paths-ignore: [ '**' ]\n",
            ),
        ),
        (
            "widened push",
            anchors.with(&anchors.push_branches_text, "branches: [ '**' ]"),
        ),
        (
            "write permissions",
            anchors.with(&anchors.permission_text, "contents: write"),
        ),
        (
            "needs decoy",
            anchors.with(runner_line, &format!("{runner_line}    needs: other\n")),
        ),
        (
            "continue-on-error",
            anchors.with(
                test_name_line,
                &format!("{test_name_line}        continue-on-error: true\n"),
            ),
        ),
        (
            "renamed job",
            anchors.with(&anchors.job_name_text, "name: Quick check"),
        ),
        (
            "quoted job name",
            anchors.with(
                &anchors.job_name_text,
                &format!(
                    "{}\"",
                    anchors.job_name_text.replacen("name: ", "name: \"", 1)
                ),
            ),
        ),
        (
            "folded scalar",
            anchors.with(name_line, &format!("{name_line}run-name: >-\n  decoy\n")),
        ),
        (
            "block scalar outside run",
            anchors.with(
                name_line,
                &format!("{name_line}run-name: |\n  pull_request:\n"),
            ),
        ),
    ]
}

fn weakened_action_and_hook_workflow_texts(anchors: &WorkflowAnchors) -> BadWorkflowTexts {
    let first_action = &anchors.first_action_text;
    let runner_line = &anchors.runner_line;
    let color_line = &anchors.color_env_line;
    let test_name_line = &anchors.test_step_name_line;
    vec![
        (
            "local composite action",
            anchors.with(first_action, "uses: ./.github/actions/setup"),
        ),
        (
            "third-party swap",
            anchors.with(&anchors.cache_action_text, "uses: evil-org/rust-cache@v2"),
        ),
        (
            "other version tag",
            anchors.with(first_action, &format!("{first_action}-other")),
        ),
        (
            "quoted action",
            anchors.with(
                first_action,
                &format!("uses: \"{}\"", anchors.first_action_reference),
            ),
        ),
        (
            "trailing comment on an action",
            anchors.with(first_action, &format!("{first_action} # pinned by tag")),
        ),
        (
            "added action",
            anchors.with(
                &anchors.fmt_step_name_line,
                &format!(
                    "      - uses: actions/setup-node@v4\n{}",
                    anchors.fmt_step_name_line
                ),
            ),
        ),
        (
            "job container",
            anchors.with(
                runner_line,
                &format!("{runner_line}    container: attacker/fake-cargo:latest\n"),
            ),
        ),
        (
            "job services",
            anchors.with(
                runner_line,
                &format!("{runner_line}    services:\n      stub:\n        image: x\n"),
            ),
        ),
        (
            "workflow defaults",
            anchors.with("jobs:\n", "defaults:\n  run:\n    shell: bash\njobs:\n"),
        ),
        (
            "step working-directory",
            anchors.with(
                test_name_line,
                &format!("{test_name_line}        working-directory: .github/stub\n"),
            ),
        ),
        (
            "BASH_ENV",
            anchors.with(
                color_line,
                &format!("{color_line}\n  BASH_ENV: .github/hook.sh"),
            ),
        ),
        (
            "GITHUB_ENV",
            anchors.with(
                color_line,
                &format!("{color_line}\n  GITHUB_ENV: .github/file"),
            ),
        ),
        (
            "toolchain input",
            anchors.with(
                &anchors.components_line,
                &format!("{}\n          toolchain: nightly", anchors.components_line),
            ),
        ),
    ]
}

fn weakened_quoting_workflow_texts(anchors: &WorkflowAnchors) -> BadWorkflowTexts {
    let test_name_line = &anchors.test_step_name_line;
    let color_line = &anchors.color_env_line;
    vec![
        (
            "quoted shell key",
            anchors.with(
                test_name_line,
                &format!("{test_name_line}        \"shell\": true {{0}}\n"),
            ),
        ),
        (
            "quoted if key",
            anchors.with(
                test_name_line,
                &format!("{test_name_line}        \"if\": false\n"),
            ),
        ),
        (
            "single-quoted key",
            anchors.with(
                test_name_line,
                &format!("{test_name_line}        'if': false\n"),
            ),
        ),
        (
            "escaped key",
            anchors.with(
                test_name_line,
                &format!("{test_name_line}        \"continue\\x2Don-error\": true\n"),
            ),
        ),
        (
            "escaped env key",
            anchors.with(color_line, &format!("{color_line}\n  \"RUST\\x46LAGS\": x")),
        ),
        (
            "space before colon",
            anchors.with(
                test_name_line,
                &format!("{test_name_line}        run : echo decoy\n"),
            ),
        ),
    ]
}

/// The round-three attacks that the line-based policy let through: each edit is the exact text of the attack.
fn round_three_workflow_texts(anchors: &WorkflowAnchors) -> BadWorkflowTexts {
    let job_name_line = &anchors.job_name_line;
    let clippy_name_line = &anchors.clippy_step_name_line;
    let test_name_line = &anchors.test_step_name_line;
    let test_command = &anchors.test_command_text;
    let job_renamed_with_decoy = anchors.with(job_name_line, "    name: Quick\n").replacen(
        &format!("        {}\n", anchors.first_action_text),
        &format!(
            "        {}\n        with:\n          {}\n",
            anchors.first_action_text, anchors.job_name_text
        ),
        1,
    );
    let second_job_with_the_required_name = format!(
        "{}\n  gate:\n{job_name_line}{}    steps:\n      - name: Checkout code\n        {}\n",
        anchors.with(job_name_line, "    name: Tests\n"),
        anchors.runner_line,
        anchors.first_action_text
    );
    vec![
        ("B1 flow mapping step with an unlisted action", anchors.with(clippy_name_line, &format!("      - {{ name: Hook, uses: evil-org/action@v1 }}\n\n{clippy_name_line}"))),
        ("B3 explicit key", anchors.with(test_command, &format!("{test_command}\n        ? shell\n        : \"true {{0}}\""))),
        ("B5a If key in other case", anchors.with(test_name_line, &format!("{test_name_line}        If: false\n"))),
        ("B5b Continue-On-Error key in other case", anchors.with(test_name_line, &format!("{test_name_line}        Continue-On-Error: true\n"))),
        ("B6 decoy triggers in a quoted scalar", anchors.with(&anchors.trigger_block, "run-name: '\n  pull_request:\n  push:\n    branches: [ master ]\n  '\non:\n  workflow_dispatch:\n")),
        ("B8 self-hosted runner", anchors.with(&anchors.runner_line, "    runs-on: self-hosted\n")),
        ("B11 lone CR hides a quoted key", anchors.with(test_name_line, &format!("{}\r        \"if\": false\n", test_name_line.trim_end()))),
        ("B12 second job with the required name", second_job_with_the_required_name),
        ("B46 flow mapping with quoted keys", anchors.with(clippy_name_line, &format!("      - {{ name: Hook, \"if\": false, \"shell\": \"true {{0}}\", \"uses\": \"evil/x@v1\" }}\n\n{clippy_name_line}"))),
        ("N12 job-level permissions", anchors.with(&anchors.runner_line, &format!("    permissions:\n      contents: write\n{}", anchors.runner_line))),
        ("N13 job renamed, name kept as a with input", job_renamed_with_decoy),
    ]
}

fn all_bad_workflow_texts(anchors: &WorkflowAnchors) -> BadWorkflowTexts {
    let mut bad_texts = weakened_command_workflow_texts(anchors);
    bad_texts.extend(weakened_trigger_and_key_workflow_texts(anchors));
    bad_texts.extend(weakened_action_and_hook_workflow_texts(anchors));
    bad_texts.extend(weakened_quoting_workflow_texts(anchors));
    bad_texts.extend(round_three_workflow_texts(anchors));
    bad_texts
}

/// One message per known bad workflow that the gate accepts or names at the wrong line.
fn known_bad_workflow_failures(anchors: &WorkflowAnchors) -> Vec<String> {
    let rendered_text = &anchors.rendered_text;
    let mut failures: Vec<String> = Vec::new();
    for (label, bad_text) in all_bad_workflow_texts(anchors) {
        let Some(problem) = ci_workflow_problem(&bad_text, rendered_text) else {
            failures.push(format!("the gate accepted this bad workflow: {label}"));
            continue;
        };
        let Some((line_number, actual_line, rendered_line)) =
            first_differing_line(&bad_text, rendered_text)
        else {
            failures.push(format!("no differing line for: {label}"));
            continue;
        };
        if trimmed_workflow_lines(&bad_text)[..line_number - 1]
            != trimmed_workflow_lines(rendered_text)[..line_number - 1]
        {
            failures.push(format!("an earlier line differs for: {label}"));
        }
        if actual_line == rendered_line {
            failures.push(format!("the differing lines are equal for: {label}"));
        }
        if !problem.contains(&format!("at line {line_number}.")) {
            failures.push(format!(
                "the message does not name line {line_number} for {label}: {problem}"
            ));
        }
    }
    failures
}

#[test]
fn every_known_bad_workflow_differs_from_the_rendered_text_and_names_the_first_differing_line() {
    let anchors = workflow_anchors(&CI_WORKFLOW_DESCRIPTION);
    let bad_text_count = all_bad_workflow_texts(&anchors).len();
    assert!(bad_text_count > 40, "the table of bad workflows shrank");
    assert_eq!(known_bad_workflow_failures(&anchors), Vec::<String>::new());
}

fn line_number_containing(rendered_text: &str, content: &str) -> usize {
    let matching_line_numbers: Vec<usize> = rendered_text
        .lines()
        .enumerate()
        .filter(|(_, line)| line.contains(content))
        .map(|(line_index, _)| line_index + 1)
        .collect();
    assert_eq!(
        matching_line_numbers.len(),
        1,
        "the rendered workflow must hold exactly one line with {content:?}"
    );
    matching_line_numbers[0]
}

#[test]
fn a_tab_a_control_character_or_a_non_ascii_character_in_a_workflow_is_named_with_its_line() {
    let anchors = workflow_anchors(&CI_WORKFLOW_DESCRIPTION);
    let rendered_text = &anchors.rendered_text;
    let fmt_command = anchors.fmt_command_text.trim_start_matches("run: ");
    let test_command = anchors.test_command_text.trim_start_matches("run: ");
    let cache_name = &anchors.cache_step_name;
    for (label, edited_text, expected_line, expected_code_point) in [
        (
            "tab indent",
            anchors.with(
                &format!("        run: {fmt_command}"),
                &format!("\trun: {fmt_command}"),
            ),
            line_number_containing(rendered_text, fmt_command),
            "U+0009",
        ),
        (
            "Cyrillic letter in a name",
            anchors.with(cache_name, &format!("{cache_name}\u{0435}")),
            line_number_containing(rendered_text, &format!("- name: {cache_name}")),
            "U+0435",
        ),
        (
            "no-break space after a command",
            anchors.with(fmt_command, &format!("{fmt_command}\u{00A0}")),
            line_number_containing(rendered_text, fmt_command),
            "U+00A0",
        ),
        (
            "form feed after a command",
            anchors.with(fmt_command, &format!("{fmt_command}\u{000C}")),
            line_number_containing(rendered_text, fmt_command),
            "U+000C",
        ),
        (
            "zero-width space in a trailing position",
            anchors.with(test_command, &format!("{test_command}\u{200B}")),
            line_number_containing(rendered_text, test_command),
            "U+200B",
        ),
    ] {
        let problem = ci_workflow_problem(&edited_text, rendered_text)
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
    let anchors = workflow_anchors(&CI_WORKFLOW_DESCRIPTION);
    let rendered_text = &anchors.rendered_text;
    let quoted_name = anchors.with(
        &anchors.job_name_text,
        &format!("name: \"{}\"", CI_WORKFLOW_DESCRIPTION.job_name),
    );
    let name_line_number = rendered_text
        .lines()
        .position(|line| line.trim() == anchors.job_name_text)
        .expect("the rendered workflow names its job")
        + 1;
    let (line_number, actual_line, rendered_line) =
        first_differing_line(&quoted_name, rendered_text).expect("a quoted name is an edit");
    assert_eq!(line_number, name_line_number);
    assert!(actual_line.contains('"') && !rendered_line.contains('"'));
    let truncated = anchors.with(&anchors.release_step_block, "");
    let (_, truncated_actual, _) =
        first_differing_line(&truncated, rendered_text).expect("a removed step is an edit");
    assert_eq!(truncated_actual, END_OF_FILE_PLACEHOLDER);
    let test_name_line = &anchors.test_step_name_line;
    let lone_carriage_return_split = anchors.with(
        test_name_line,
        &format!("{}\r        \"if\": false\n", test_name_line.trim_end()),
    );
    let (split_line_number, split_actual, _) =
        first_differing_line(&lone_carriage_return_split, rendered_text)
            .expect("a lone CR is a line break");
    assert_eq!(split_actual, "        \"if\": false");
    assert_eq!(
        split_line_number,
        trimmed_workflow_lines(rendered_text)
            .iter()
            .position(|line| line == test_name_line.trim_end())
            .expect("the test step is rendered")
            + 2
    );
}

fn leak_text(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

fn description_with_step_replaced(
    step_index: usize,
    replacement_step: WorkflowStep,
) -> CiWorkflowDescription {
    let mut steps: Vec<WorkflowStep> = CI_WORKFLOW_DESCRIPTION.steps.to_vec();
    steps[step_index] = replacement_step;
    CiWorkflowDescription {
        steps: Box::leak(steps.into_boxed_slice()),
        ..CI_WORKFLOW_DESCRIPTION
    }
}

fn step_with_action_reference(step: WorkflowStep, new_reference: &'static str) -> WorkflowStep {
    match step.action {
        WorkflowStepAction::UseAction {
            with_components, ..
        } => WorkflowStep {
            action: WorkflowStepAction::UseAction {
                action_reference: new_reference,
                with_components,
            },
            ..step
        },
        WorkflowStepAction::RunCommand { .. } => {
            panic!("the step runs a command and has no action reference")
        }
    }
}

fn allowed_references_with(replaced: &str, replacement: &'static str) -> Vec<&'static str> {
    ALLOWED_ACTION_REFERENCES
        .iter()
        .map(|reference| {
            if *reference == replaced {
                replacement
            } else {
                *reference
            }
        })
        .collect()
}

type LegitimateEdit = (&'static str, CiWorkflowDescription, Vec<&'static str>);

// Reason: one table of cases, one row per edit; splitting it would hide a row.
#[allow(clippy::too_many_lines)]
fn legitimate_dual_edits() -> Vec<LegitimateEdit> {
    let steps = CI_WORKFLOW_DESCRIPTION.steps;
    let first_index = first_action_step_index(&CI_WORKFLOW_DESCRIPTION);
    let cache_index = last_action_step_index(&CI_WORKFLOW_DESCRIPTION);
    let first_reference = action_reference_of_step(&steps[first_index]).expect("an action step");
    let cache_reference = action_reference_of_step(&steps[cache_index]).expect("an action step");
    let bumped_first = leak_text(format!("{first_reference}.1"));
    let bumped_cache = leak_text(format!("{cache_reference}.1"));
    let unchanged_references = ALLOWED_ACTION_REFERENCES.to_vec();
    let extended_components = leak_text(format!(
        "{}, llvm-tools",
        components_of_description(&CI_WORKFLOW_DESCRIPTION)
    ));
    let toolchain_index = steps
        .iter()
        .position(|step| {
            matches!(
                step.action,
                WorkflowStepAction::UseAction {
                    with_components: Some(_),
                    ..
                }
            )
        })
        .expect("the description has a step with components");
    let toolchain_step = steps[toolchain_index];
    let extended_toolchain = WorkflowStep {
        action: match toolchain_step.action {
            WorkflowStepAction::UseAction {
                action_reference, ..
            } => WorkflowStepAction::UseAction {
                action_reference,
                with_components: Some(extended_components),
            },
            WorkflowStepAction::RunCommand { .. } => {
                unreachable!("the toolchain step uses an action")
            }
        },
        ..toolchain_step
    };
    vec![
        (
            "action tag bump",
            description_with_step_replaced(
                first_index,
                step_with_action_reference(steps[first_index], bumped_first),
            ),
            allowed_references_with(first_reference, bumped_first),
        ),
        (
            "cache action tag bump",
            description_with_step_replaced(
                cache_index,
                step_with_action_reference(steps[cache_index], bumped_cache),
            ),
            allowed_references_with(cache_reference, bumped_cache),
        ),
        (
            "renamed step",
            description_with_step_replaced(
                cache_index,
                WorkflowStep {
                    step_name: value_other_than(
                        steps[cache_index].step_name,
                        "Cache Cargo",
                        "Cache Build Artifacts",
                    ),
                    ..steps[cache_index]
                },
            ),
            unchanged_references.clone(),
        ),
        (
            "another runner",
            CiWorkflowDescription {
                runner: value_other_than(
                    CI_WORKFLOW_DESCRIPTION.runner,
                    "ubuntu-24.04",
                    "ubuntu-22.04",
                ),
                ..CI_WORKFLOW_DESCRIPTION
            },
            unchanged_references.clone(),
        ),
        (
            "another workflow name",
            CiWorkflowDescription {
                workflow_name: value_other_than(
                    CI_WORKFLOW_DESCRIPTION.workflow_name,
                    "Rust CI",
                    "Pipeline",
                ),
                ..CI_WORKFLOW_DESCRIPTION
            },
            unchanged_references.clone(),
        ),
        (
            "another colour setting",
            CiWorkflowDescription {
                terminal_color: value_other_than(
                    CI_WORKFLOW_DESCRIPTION.terminal_color,
                    "never",
                    "auto",
                ),
                ..CI_WORKFLOW_DESCRIPTION
            },
            unchanged_references.clone(),
        ),
        (
            "another push branch",
            CiWorkflowDescription {
                push_branch: value_other_than(CI_WORKFLOW_DESCRIPTION.push_branch, "main", "trunk"),
                ..CI_WORKFLOW_DESCRIPTION
            },
            unchanged_references.clone(),
        ),
        (
            "another toolchain component",
            description_with_step_replaced(toolchain_index, extended_toolchain),
            unchanged_references,
        ),
    ]
}

/// An example value for a legitimate edit that differs from the current one, so the example stays an edit after the workflow adopts it.
fn value_other_than(
    current_value: &str,
    first_choice: &'static str,
    second_choice: &'static str,
) -> &'static str {
    if current_value == first_choice {
        second_choice
    } else {
        first_choice
    }
}

#[test]
fn a_legitimate_edit_made_in_the_workflow_and_the_description_together_passes_every_check() {
    for (label, description, allowed_references) in legitimate_dual_edits() {
        let problems = ci_description_problems(&description, &allowed_references);
        assert!(problems.is_empty(), "{label}: {problems:?}");
        let anchors = workflow_anchors(&description);
        assert_eq!(
            ci_workflow_problem(&anchors.rendered_text, &anchors.rendered_text),
            None,
            "{label}"
        );
        assert_ne!(
            anchors.rendered_text,
            rendered_ci_workflow(),
            "the edit changed nothing: {label}"
        );
        assert_eq!(
            known_bad_workflow_failures(&anchors),
            Vec::<String>::new(),
            "a regression text broke after: {label}"
        );
    }
}

#[test]
// Reason: one table of cases, one row per edit; splitting it would hide a row.
#[allow(clippy::too_many_lines)]
fn a_description_field_that_can_carry_extra_yaml_or_an_unlisted_action_fails() {
    let clippy_index = step_index_running(&CI_WORKFLOW_DESCRIPTION, CLIPPY_COMMAND_PREFIX);
    let test_index = step_index_running(&CI_WORKFLOW_DESCRIPTION, TEST_COMMAND_PREFIX);
    let first_index = first_action_step_index(&CI_WORKFLOW_DESCRIPTION);
    let steps = CI_WORKFLOW_DESCRIPTION.steps;
    let named = |step_index: usize, step_name: &'static str| {
        description_with_step_replaced(
            step_index,
            WorkflowStep {
                step_name,
                ..steps[step_index]
            },
        )
    };
    let running = |step_index: usize, command: &'static str| {
        description_with_step_replaced(
            step_index,
            WorkflowStep {
                action: WorkflowStepAction::RunCommand { command },
                ..steps[step_index]
            },
        )
    };
    let using = |action_reference: &'static str, with_components: Option<&'static str>| {
        description_with_step_replaced(
            first_index,
            WorkflowStep {
                action: WorkflowStepAction::UseAction {
                    action_reference,
                    with_components,
                },
                ..steps[first_index]
            },
        )
    };
    let bad_descriptions: Vec<(&str, CiWorkflowDescription)> = vec![
        (
            "P3 if: false through a step name",
            named(clippy_index, "Cargo Clippy\n        if: false"),
        ),
        (
            "T9 continue-on-error through a step name",
            named(test_index, "Cargo Test\n        continue-on-error: true"),
        ),
        (
            "T10 BASH_ENV through the colour",
            CiWorkflowDescription {
                terminal_color: "always\n  BASH_ENV: .github/hook.sh",
                ..CI_WORKFLOW_DESCRIPTION
            },
        ),
        (
            "a line break in the runner",
            CiWorkflowDescription {
                runner: "ubuntu-latest\n    if: false",
                ..CI_WORKFLOW_DESCRIPTION
            },
        ),
        (
            "a line break in the push branch",
            CiWorkflowDescription {
                push_branch: "master ]\n  schedule: [",
                ..CI_WORKFLOW_DESCRIPTION
            },
        ),
        (
            "a quote in the push branch",
            CiWorkflowDescription {
                push_branch: "'**'",
                ..CI_WORKFLOW_DESCRIPTION
            },
        ),
        (
            "a line break in the workflow name",
            CiWorkflowDescription {
                workflow_name: "CI\nrun-name: x",
                ..CI_WORKFLOW_DESCRIPTION
            },
        ),
        (
            "a colon in the job name",
            CiWorkflowDescription {
                job_name: "Build: Test",
                ..CI_WORKFLOW_DESCRIPTION
            },
        ),
        ("a hash in a step name", named(test_index, "Cargo Test # x")),
        (
            "a double quote in a step name",
            named(test_index, "Cargo \"Test\""),
        ),
        (
            "a single quote in a step name",
            named(test_index, "Cargo 'Test'"),
        ),
        ("a brace in a step name", named(test_index, "Cargo {Test}")),
        (
            "a bracket in a step name",
            named(test_index, "Cargo [Test]"),
        ),
        ("an empty step name", named(test_index, "")),
        (
            "a non-ASCII step name",
            named(test_index, "Cargo T\u{0435}st"),
        ),
        (
            "P2 a docker action",
            using("docker://evil/image:latest", None),
        ),
        (
            "T13 an unlisted action",
            using("evil-org/rust-cache@v2", None),
        ),
        (
            "a line break in the components",
            using(
                ALLOWED_ACTION_REFERENCES[0],
                Some("clippy\n        shell: x"),
            ),
        ),
        (
            "a command that chains with a semicolon",
            running(test_index, "cargo test --verbose; true"),
        ),
        (
            "a command that chains with and",
            running(test_index, "cargo test --verbose && true"),
        ),
        (
            "a command that pipes",
            running(test_index, "cargo test --verbose | tee log"),
        ),
        (
            "a command that redirects output",
            running(test_index, "cargo test --verbose > log"),
        ),
        (
            "a command that redirects input",
            running(test_index, "cargo test --verbose < log"),
        ),
        (
            "a command that expands a variable",
            running(test_index, "cargo test $EXTRA"),
        ),
        (
            "a command that substitutes",
            running(test_index, "cargo test \x60true\x60"),
        ),
        (
            "a command that is not cargo",
            running(test_index, "echo cargo test"),
        ),
        ("a command that is only cargo", running(test_index, "cargo")),
        (
            "a command with a line break",
            running(test_index, "cargo test\n        shell: x"),
        ),
    ];
    for (label, description) in bad_descriptions {
        assert!(
            !ci_description_problems(&description, &ALLOWED_ACTION_REFERENCES).is_empty(),
            "the description check accepted: {label}"
        );
    }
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

/// The label and the text after it of a reference definition line such as "[label]: path".
fn split_reference_definition(line: &str) -> Option<(&str, &str)> {
    let after_bracket = line.trim_start().strip_prefix(LINK_TEXT_START)?;
    let (label, after_label) = after_bracket.split_once(REFERENCE_DEFINITION_SEPARATOR)?;
    (!label.is_empty() && !label.starts_with(FOOTNOTE_LABEL_PREFIX)).then_some((label, after_label))
}

/// The label and the destination of a reference definition line such as "[label]: path".
fn reference_definition_parts(line: &str) -> Option<(&str, &str)> {
    let (label, after_label) = split_reference_definition(line)?;
    let destination_text = after_label.trim_start();
    if let Some(angle_destination) = destination_text.strip_prefix('<') {
        return angle_destination
            .split_once('>')
            .map(|(destination, _)| (label, destination));
    }
    destination_text
        .split_whitespace()
        .next()
        .map(|destination| (label, destination))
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

/// The text a reader sees as prose: no fenced code, no code span, no HTML comment.
fn visible_markdown_text(markdown_text: &str) -> String {
    strip_html_comments(&strip_code_spans(&strip_fenced_code(markdown_text)))
}

#[derive(Debug)]
struct InlineLink<'a> {
    destination: &'a str,
    text: &'a str,
    is_image: bool,
}

/// The text between the bracket pair that closes at the given index, and whether an image marker
/// stands before it. The search stops at the start of the paragraph.
fn link_text_before(visible_text: &str, closing_bracket_at: usize) -> (&str, bool) {
    let paragraph_start = visible_text[..closing_bracket_at]
        .rfind(PARAGRAPH_BREAK)
        .map_or(0, |break_at| break_at + PARAGRAPH_BREAK.len());
    let mut nested_depth = 0_usize;
    for (position, character) in visible_text[paragraph_start..closing_bracket_at]
        .char_indices()
        .rev()
    {
        match character {
            LINK_TEXT_END => nested_depth += 1,
            LINK_TEXT_START if nested_depth == 0 => {
                let text_start = paragraph_start + position;
                let is_image = visible_text[..text_start].ends_with(IMAGE_MARKER);
                return (&visible_text[text_start + 1..closing_bracket_at], is_image);
            }
            LINK_TEXT_START => nested_depth -= 1,
            _ => {}
        }
    }
    ("", false)
}

fn inline_links(visible_text: &str) -> Vec<InlineLink<'_>> {
    visible_text
        .match_indices("](")
        .filter_map(|(closing_bracket_at, _)| {
            let destination = inline_link_destination(&visible_text[closing_bracket_at + 2..])?;
            let (text, is_image) = link_text_before(visible_text, closing_bracket_at);
            Some(InlineLink {
                destination,
                text,
                is_image,
            })
        })
        .collect()
}

/// Every inline link, image and reference definition outside fenced code, code spans and HTML
/// comments, without anchor or query. A link that renders nothing is still read: it must resolve.
fn extract_relative_link_targets(markdown_text: &str) -> Vec<String> {
    let visible_text = visible_markdown_text(markdown_text);
    let inline_destinations = inline_links(&visible_text)
        .into_iter()
        .map(|link| link.destination);
    let definition_destinations = visible_text
        .lines()
        .filter_map(reference_definition_parts)
        .map(|(_, destination)| destination);
    inline_destinations
        .chain(definition_destinations)
        .filter_map(relative_path_of_link_destination)
        .collect()
}

fn normalize_reference_label(label: &str) -> String {
    label
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
        .to_lowercase()
}

/// True when the text before and after a bracket pair that holds the label make a visible
/// reference: not an inline link, not an image, not the text of a full reference.
fn is_visible_reference_form(text_before: &str, text_after: &str) -> bool {
    if text_after.starts_with('(') || text_before.ends_with(IMAGE_MARKER) {
        return false;
    }
    if text_after.starts_with("[]") {
        return true;
    }
    if text_after.starts_with(LINK_TEXT_START) {
        return false;
    }
    if text_before.ends_with(LINK_TEXT_END) {
        let (link_text, is_image) = link_text_before(text_before, text_before.len() - 1);
        return !is_image && !link_text.trim().is_empty();
    }
    true
}

fn is_reference_used(usage_text: &str, normalized_label: &str) -> bool {
    usage_text
        .match_indices(LINK_TEXT_START)
        .any(|(label_start, _)| {
            let after_start = &usage_text[label_start + 1..];
            let Some(label_length) = after_start.find(LINK_TEXT_END) else {
                return false;
            };
            let label_text = &after_start[..label_length];
            !label_text.contains(LINK_TEXT_START)
                && normalize_reference_label(label_text) == normalized_label
                && is_visible_reference_form(
                    &usage_text[..label_start],
                    &after_start[label_length + 1..],
                )
        })
}

/// The links that a reader of the rendered page can follow: an inline link with text that is not an
/// image, and a reference definition that a visible reference uses.
fn extract_counted_link_targets(markdown_text: &str) -> Vec<String> {
    let visible_text = visible_markdown_text(markdown_text);
    let usage_text = visible_text
        .lines()
        .filter(|line| split_reference_definition(line).is_none())
        .collect::<Vec<&str>>()
        .join("\n");
    let inline_destinations = inline_links(&visible_text)
        .into_iter()
        .filter(|link| !link.is_image && !link.text.trim().is_empty())
        .map(|link| link.destination);
    let used_definition_destinations = visible_text
        .lines()
        .filter_map(reference_definition_parts)
        .filter(|(label, _)| is_reference_used(&usage_text, &normalize_reference_label(label)))
        .map(|(_, destination)| destination);
    inline_destinations
        .chain(used_definition_destinations)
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

/// A link that ends with a slash names a directory; a file written with a slash is a dead link on GitHub.
fn link_target_exists(root_directory: &Path, relative_path: &Path, link_target: &str) -> bool {
    exists_with_exact_letter_case(root_directory, relative_path)
        && (!link_target.ends_with(ROOT_RELATIVE_PREFIX)
            || root_directory.join(relative_path).is_dir())
}

#[test]
fn every_relative_markdown_link_resolves_to_an_existing_file() {
    for document_path in shipped_document_paths() {
        let document_text = read_repository_text(&document_path);
        // Gate 8 reports a form the readers cannot read; one cause gives one message.
        if has_unreadable_form(&document_path, &document_text) {
            continue;
        }
        for link_target in extract_relative_link_targets(&document_text) {
            let resolved_path = resolve_relative_link(&document_path, &link_target)
                .unwrap_or_else(|| {
                    panic!(
                        "LINK ABOVE ROOT: {document_path} links to {link_target:?}, which climbs above the repository root. \
                         Fix the link."
                    )
                });
            assert!(
                link_target_exists(&repository_file(""), &resolved_path, &link_target),
                "BROKEN LINK: {document_path} links to {link_target:?}, which resolves to {} and does not exist \
                 with exactly that letter case (or is a file written with a trailing slash). Fix the link or restore the file.",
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
fn a_reference_definition_has_a_label_and_a_destination_that_ends_at_whitespace() {
    let markdown = "[]: docs/empty-label.md\n[v]: docs/v.md \"Title\"\n[w]: docs/w.md 'Title'\n[x]: docs/x.md (Title)\n";
    assert_eq!(
        extract_relative_link_targets(markdown),
        vec!["docs/v.md", "docs/w.md", "docs/x.md"]
    );
}

#[test]
fn links_inside_html_comments_are_not_read() {
    let markdown = "<!-- [a](docs/nope-a.md) -->\n<!--\n[b](docs/nope-b.md)\n[c]: docs/nope-c.md\n-->\n[d](docs/d.md) <!-- [e](docs/nope-e.md) --> [f](docs/f.md)\n";
    assert_eq!(
        extract_relative_link_targets(markdown),
        vec!["docs/d.md", "docs/f.md"]
    );
}

#[test]
fn a_destination_that_ends_with_a_slash_must_be_a_directory() {
    let scratch_directory =
        std::env::temp_dir().join(format!("bss-docs-drift-slash-{}", std::process::id()));
    std::fs::create_dir_all(scratch_directory.join("docs")).expect("create the scratch directory");
    std::fs::write(scratch_directory.join("docs").join("a.md"), "a").expect("write a file");
    let results = [
        link_target_exists(&scratch_directory, Path::new("docs"), "docs/"),
        link_target_exists(&scratch_directory, Path::new("docs"), "docs"),
        link_target_exists(&scratch_directory, Path::new("docs/a.md"), "docs/a.md"),
        link_target_exists(&scratch_directory, Path::new("docs/a.md"), "docs/a.md/"),
        link_target_exists(&scratch_directory, Path::new("docs/b"), "docs/b/"),
    ];
    std::fs::remove_dir_all(&scratch_directory).expect("remove the scratch directory");
    assert_eq!(results, [true, true, true, false, false]);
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
    let block = "[workspace.lints.rust]\nunsafe_code = \"allow\"\n";
    let expected = vec![vec![
        "[workspace.lints.rust]".to_string(),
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
        "\x60\x60\x60\x60toml\n[workspace.lints.rust]\n\x60\x60\x60\nunsafe_code = \"allow\"\n\x60\x60\x60\x60\n";
    assert_eq!(
        extract_lint_blocks(shorter_inner_fence),
        vec![vec![
            "[workspace.lints.rust]".to_string(),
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
// The readers are line readers, not a CommonMark parser: a form that is neither listed here nor
// read correctly by them can still pass.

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

/// The line without its HTML comments, one line at a time; the flag carries a comment that
/// is still open from an earlier line.
fn strip_html_comments_of_line(line: &str, is_inside_comment: &mut bool) -> String {
    let mut visible_line = String::new();
    let mut remaining_text = line;
    loop {
        if *is_inside_comment {
            let Some(close_at) = remaining_text.find(HTML_COMMENT_CLOSE) else {
                return visible_line;
            };
            remaining_text = &remaining_text[close_at + HTML_COMMENT_CLOSE.len()..];
            *is_inside_comment = false;
        } else {
            let Some(open_at) = remaining_text.find(HTML_COMMENT_OPEN) else {
                visible_line.push_str(remaining_text);
                return visible_line;
            };
            visible_line.push_str(&remaining_text[..open_at]);
            remaining_text = &remaining_text[open_at + HTML_COMMENT_OPEN.len()..];
            *is_inside_comment = true;
        }
    }
}

/// The name of every raw HTML tag that starts in the line: a less-than sign, an optional slash,
/// a letter, and a name that ends at a space, a greater-than sign, a slash and a greater-than
/// sign, or the end of the line. Autolinks and a less-than sign before a space are not tags.
fn find_html_tag_names(line_without_code_spans: &str) -> Vec<String> {
    line_without_code_spans
        .match_indices(HTML_TAG_START)
        .filter_map(|(tag_start, _)| {
            let after_start = &line_without_code_spans[tag_start + HTML_TAG_START.len_utf8()..];
            let after_slash = after_start
                .strip_prefix(HTML_CLOSING_TAG_MARKER)
                .unwrap_or(after_start);
            if !after_slash.starts_with(|first: char| first.is_ascii_alphabetic()) {
                return None;
            }
            let name_length = after_slash
                .chars()
                .take_while(|character| character.is_ascii_alphanumeric() || *character == '-')
                .count();
            let (tag_name, after_name) = after_slash.split_at(name_length);
            let ends_the_name = after_name.is_empty()
                || after_name.starts_with(char::is_whitespace)
                || after_name.starts_with(HTML_TAG_END)
                || after_name.starts_with(HTML_SELF_CLOSING_TAG_END);
            ends_the_name.then(|| tag_name.to_string())
        })
        .collect()
}

/// The escaped characters (a backslash before a backtick, a bracket or a parenthesis) outside
/// code spans. The readers do not know escapes, so they read the escaped text as live.
fn find_escaped_characters(line: &str) -> Vec<char> {
    let characters: Vec<char> = line.chars().collect();
    let mut escaped_characters: Vec<char> = Vec::new();
    let mut position = 0;
    while position < characters.len() {
        let character = characters[position];
        if character == ESCAPING_BACKSLASH {
            match characters.get(position + 1) {
                Some(next) if ESCAPED_CHARACTERS_THE_READERS_DO_NOT_KNOW.contains(next) => {
                    escaped_characters.push(*next);
                    position += 2;
                }
                Some(&ESCAPING_BACKSLASH) => position += 2,
                _ => position += 1,
            }
        } else if character == CODE_SPAN_DELIMITER {
            let run_length = count_code_span_delimiters_at(&characters, position);
            position = find_code_span_end(&characters, position + run_length, run_length)
                .unwrap_or(position + run_length);
        } else {
            position += 1;
        }
    }
    escaped_characters
}

#[derive(Debug)]
struct AnalyzedLine<'a> {
    line_number: usize,
    raw_text: &'a str,
    visible_text: String,
    is_fence_opener: bool,
}

impl AnalyzedLine<'_> {
    fn has_text(&self) -> bool {
        self.is_fence_opener || !self.visible_text.trim().is_empty()
    }

    fn indentation(&self) -> usize {
        self.raw_text
            .chars()
            .take_while(|character| *character == ' ')
            .count()
    }
}

/// The lines outside fenced code, plus the lines that open a fence, each with its text minus
/// code spans and HTML comments.
fn analyze_lines(markdown_text: &str) -> Vec<AnalyzedLine<'_>> {
    let mut is_inside_comment = false;
    lines_outside_fences(markdown_text)
        .into_iter()
        .map(|outside_line| AnalyzedLine {
            line_number: outside_line.line_number,
            raw_text: outside_line.text,
            visible_text: strip_html_comments_of_line(
                &strip_code_spans_of_line(outside_line.text),
                &mut is_inside_comment,
            ),
            is_fence_opener: outside_line.is_fence_opener,
        })
        .collect()
}

/// Indented four or more spaces, and the nearest earlier line that is indented less is not a
/// list item: that is indented code, which the readers and `CommonMark` disagree about.
fn indented_code_violation(
    document_path: &str,
    analyzed_lines: &[AnalyzedLine<'_>],
    line_index: usize,
) -> Option<String> {
    let line = &analyzed_lines[line_index];
    let indentation = line.indentation();
    if indentation < MINIMUM_INDENTED_CODE_SPACES || !line.has_text() {
        return None;
    }
    let is_inside_list_item = analyzed_lines[..line_index]
        .iter()
        .rev()
        .filter(|earlier_line| earlier_line.has_text())
        .find(|earlier_line| earlier_line.indentation() < indentation)
        .is_some_and(|earlier_line| {
            strip_list_marker(earlier_line.visible_text.trim_start()).is_some()
        });
    (!is_inside_list_item).then(|| {
        format!(
            "{document_path} line {}: a line indented four or more spaces outside a list item is indented code, \
             and the readers of the gates and Markdown disagree about it. Write the code in a fenced block \
             (three backticks on their own lines) and remove the indentation",
            line.line_number
        )
    })
}

fn reference_definition_violation(
    document_path: &str,
    line_number: usize,
    content: &str,
    has_container_prefix: bool,
) -> Option<String> {
    let (_, after_label) = split_reference_definition(content)?;
    if has_container_prefix {
        Some(format!(
            "{document_path} line {line_number}: a reference definition inside a list item or a block quote \
             is not read. Write it at the start of its own line, or write an inline link ](path) instead"
        ))
    } else if after_label.trim().is_empty() {
        Some(format!(
            "{document_path} line {line_number}: a reference definition with its destination on the next line \
             is not read. Write the destination on the same line: [label]: path"
        ))
    } else {
        None
    }
}

fn line_form_violations(document_path: &str, line: &AnalyzedLine<'_>) -> Vec<String> {
    let mut violations: Vec<String> = Vec::new();
    if line.is_fence_opener || !line.has_text() {
        return violations;
    }
    let line_number = line.line_number;
    let (content, has_container_prefix) = strip_container_prefixes(&line.visible_text);
    if has_container_prefix && parse_fence_line(content).is_some() {
        violations.push(format!(
            "{document_path} line {line_number}: a code fence opens inside a list item or a block quote, \
             and the readers of the gates do not see it. Put the fence on its own line, with no list \
             marker or > before it"
        ));
    }
    violations.extend(reference_definition_violation(
        document_path,
        line_number,
        content,
        has_container_prefix,
    ));
    for tag_name in find_html_tag_names(&line.visible_text) {
        violations.push(format!(
            "{document_path} line {line_number}: the raw HTML tag {HTML_TAG_START}{tag_name} is not read by the gates \
             (a link or an entity inside it is invisible to them). Write Markdown instead, or put the text in a code span"
        ));
    }
    for escaped_character in find_escaped_characters(line.raw_text) {
        violations.push(format!(
            "{document_path} line {line_number}: a backslash before {escaped_character:?} is not read by the gates, \
             which read the escaped text as live. Remove the backslash, or put the text in a code span"
        ));
    }
    violations
}

/// Each violation names the file, the line and what to write instead. Fenced code is skipped, as
/// the readers skip it; a fence the readers do not see as a fence is itself reported here.
fn unreadable_markdown_violations(document_path: &str, markdown_text: &str) -> Vec<String> {
    let analyzed_lines = analyze_lines(markdown_text);
    let mut violations: Vec<String> = Vec::new();
    for (line_index, line) in analyzed_lines.iter().enumerate() {
        violations.extend(indented_code_violation(
            document_path,
            &analyzed_lines,
            line_index,
        ));
        violations.extend(line_form_violations(document_path, line));
    }
    violations
}

/// True when gate 8 reports the document; the readers of gates 2, 5 and 7 skip such a document so
/// that one cause gives one message.
fn has_unreadable_form(document_path: &str, markdown_text: &str) -> bool {
    !unreadable_markdown_violations(document_path, markdown_text).is_empty()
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
fn a_list_marker_needs_whitespace_after_it() {
    let fence = "\x60\x60\x60";
    let document = format!("intro\n-{fence}text\n1.{fence}text\n>x\n");
    assert_eq!(
        unreadable_markdown_violations("README.md", &document),
        Vec::<String>::new()
    );
}

#[test]
fn readable_fences_and_list_items_are_not_reported() {
    let fence = "\x60\x60\x60";
    let document = format!(
        "- item with \x60code\x60 inline\n- item\n\n  {fence}text\n  code\n  {fence}\n\n1. step\n\n{fence}\n- {fence}\n> [r]: docs/in-fence.md\n<a href=\"x\">\n    indented in a fence\n{fence}\n\n> quote\n- [ ] task\n- [x] done\n\n2. Strict\n   - No dead code\n     {fence}toml\n     [lints.rust]\n\n     unsafe_code = \"forbid\"\n     {fence}\n   - next\n\n- item\n\n    a second paragraph of the item\n<https://example.org> and <me@example.org> and a < b\n"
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
        assert!(!violations.is_empty(), "not reported: {label}");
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
fn a_raw_html_tag_fails_with_file_and_line() {
    for html_text in [
        "<a href=\"docs/nope.md\">notes</a>",
        "text <img alt=\"x\" src=docs/nope.png>",
        "<img src",
        "<span hidden>[ADR](docs/adr/0004-new.md)</span>",
        "a </span> b",
        "<br/>",
        "<br />",
        "<details>",
        "<A HREF=\"x\">",
        "Vec<String> in prose",
        "<h1 class=x",
    ] {
        let violations =
            unreadable_markdown_violations("README.md", &format!("intro\n{html_text}\n"));
        assert!(!violations.is_empty(), "not reported: {html_text}");
        assert!(
            violations[0].starts_with("README.md line 2: the raw HTML tag <")
                && violations[0].contains("Write Markdown instead"),
            "{html_text}: {violations:?}"
        );
    }
    for readable in [
        "the href attribute is not read",
        "\x60<a href=\"x\">\x60 is shown as code",
        "a < b and c > d and 1<2 and <= and <3",
        "<https://example.org/x> and <me@example.org> and <docs/a.md>",
        "<!-- <b>hidden</b> --> text",
        "<!-- paper-grid:start -->",
        "text <!-- one --> and <!-- two --> end",
    ] {
        assert!(
            unreadable_markdown_violations("README.md", readable).is_empty(),
            "reported: {readable}"
        );
    }
    let multiline_comment = "intro\n<!--\n<b>hidden</b>\n    indented\n-->\ntext\n";
    assert_eq!(
        unreadable_markdown_violations("README.md", multiline_comment),
        Vec::<String>::new()
    );
    let tag_after_comment = "intro\n<!-- a --> <b>\n";
    assert_eq!(
        unreadable_markdown_violations("README.md", tag_after_comment).len(),
        1
    );
}

#[test]
fn indented_code_outside_a_list_item_fails_with_file_and_line() {
    let fence = "\x60\x60\x60";
    for (label, document, expected_line) in [
        ("after a paragraph", "intro\n\n    code\n".to_string(), 3),
        (
            "after a heading",
            "# Title\n\n    [x](docs/nope.md)\n".to_string(),
            3,
        ),
        ("at the start", "    code\n".to_string(), 1),
        (
            "a continuation of a paragraph",
            "intro\n    more\n".to_string(),
            2,
        ),
        (
            "a pseudo fence after a paragraph",
            format!("intro\n    {fence}text\n[dead](docs/nope.md)\n"),
            2,
        ),
        (
            "a pseudo list fence",
            "intro\n\n    - \x60\x60\x60text\n".to_string(),
            3,
        ),
        (
            "after a table",
            "| a | b |\n|---|---|\n\n     indented\n".to_string(),
            4,
        ),
        (
            "after a numbered paragraph",
            "1. item\n\nparagraph\n\n    code\n".to_string(),
            5,
        ),
    ] {
        let violations = unreadable_markdown_violations("README.md", &document);
        assert!(!violations.is_empty(), "{label}: {violations:?}");
        assert!(
            violations[0].starts_with(&format!(
                "README.md line {expected_line}: a line indented four"
            )) && violations[0].contains("fenced block"),
            "{label}: {violations:?}"
        );
    }
    for (label, document) in [
        (
            "a continuation of a list item",
            "- item\n    more\n".to_string(),
        ),
        (
            "a second paragraph of a list item",
            "1. item\n\n    second\n".to_string(),
        ),
        ("a nested list", "- a\n  - b\n      deep\n".to_string()),
        (
            "a fence in a list item",
            format!("- item\n\n    {fence}text\n    code\n    {fence}\n"),
        ),
        ("three spaces", "intro\n   not code\n".to_string()),
        (
            "a comment only line",
            "intro\n<!--\n        hidden\n-->\n".to_string(),
        ),
        (
            "indentation inside a fence",
            format!("{fence}\n        code\n{fence}\n"),
        ),
        (
            "a blank line with spaces",
            "intro\n      \nmore\n".to_string(),
        ),
    ] {
        assert_eq!(
            unreadable_markdown_violations("README.md", &document),
            Vec::<String>::new(),
            "reported: {label}"
        );
    }
}

#[test]
fn a_backslash_before_a_backtick_bracket_or_parenthesis_outside_code_fails() {
    let backtick = "\x60";
    for escaped_text in [
        format!("A \\{backtick}&#83;OTA\\{backtick} engine."),
        "\\[x\\](docs/nope.md)".to_string(),
        "a\\](docs/nope.md)".to_string(),
        "a \\(b\\) c".to_string(),
        "\\\\\\[x]".to_string(),
        format!("a \\{backtick} b"),
    ] {
        let violations =
            unreadable_markdown_violations("README.md", &format!("intro\n{escaped_text}\n"));
        assert!(!violations.is_empty(), "not reported: {escaped_text}");
        assert!(
            violations[0].starts_with("README.md line 2: a backslash before")
                && violations[0].contains("Remove the backslash"),
            "{escaped_text}: {violations:?}"
        );
    }
    for readable in [
        format!("{backtick}\\[x\\]{backtick} in a span"),
        "a backslash \\ before a space and a path c:\\dir\\file".to_string(),
        "a double backslash \\\\[x] keeps the bracket live".to_string(),
        format!("{backtick}{backtick}a \\{backtick} b{backtick}{backtick}"),
    ] {
        assert!(
            unreadable_markdown_violations("README.md", &readable).is_empty(),
            "reported: {readable}"
        );
    }
}

#[test]
fn a_document_with_an_unreadable_form_is_skipped_by_the_other_readers() {
    let fence = "\x60\x60\x60";
    assert!(has_unreadable_form(
        "README.md",
        &format!("- {fence}text\n[x](docs/nope.md)\n")
    ));
    assert!(has_unreadable_form("README.md", "intro\n    code\n"));
    assert!(!has_unreadable_form(
        "README.md",
        "intro\n\n[x](docs/nope.md)\n"
    ));
}
