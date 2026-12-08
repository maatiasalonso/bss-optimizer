# ADR 0003: Drift gates between the documents and the code

Status: accepted, 2026-12-06
Owner: the repository owner

## Context

The README used to carry speed and quality figures that no run produced, and a lint block and CLI defaults that had
drifted from `Cargo.toml` and `src/presentation/cli.rs`. Correcting them once (ADR 0001, ADR 0002) does not keep
them correct. A set of plain cargo tests in `tests/docs_drift.rs` now fail when a document disagrees with the code or with
the stored benchmark file. They run in the existing CI job `Build, Test & Lint` because that job runs `cargo test`.

The gates compare documents with files in the repository. The stored `benchmarks/paper-grid.json` is pinned to its own
machine and source, and no gate measures anything at run time. A new machine or a slow runner therefore breaks nothing.

The gates are closed-world where they can be: a gate states exactly what is allowed and rejects everything else, instead
of listing forbidden forms. Line-based lists of forbidden forms did not converge: every review round found another YAML or
Markdown spelling that the list did not know. Where a reader cannot understand a form, the gate fails with a message that
names the file, the line and what to write instead; it never skips the form silently.

## The gates

| # | Test | Covers | Cannot catch |
|---|---|---|---|
| 1 | `readme_paper_grid_table_equals_the_rendering_of_the_stored_file` | `README.md` holds exactly one `paper-grid:start` and one `paper-grid:end` marker, and the text between them equals what `render_markdown_table` (the function the CLI uses) renders from `benchmarks/paper-grid.json`. | A stored file that no longer matches the code: the gate compares the README with the file, not the file with a fresh run. |
| 2 | `every_quoted_lint_block_equals_cargo_toml_lint_tables` | Every fenced toml block that contains a lints table, in every shipped document (the root documents, the pull request template and every file under `docs/adr`, whatever its extension), equals the `[lints.*]` tables of `Cargo.toml` line by line. A lints table is a header whose name starts with `lints`, spaces inside the brackets allowed. The fence is three or more backticks or tildes, and the first word of its info string, split at spaces and commas, is `toml` in any letter case. `AGENTS.md` and `CONTRIBUTING.md` must each hold one. A block opened on a list item or block quote line is not read here; gate 8 fails it. | Lint levels set outside the workflow and `Cargo.toml` tables (see the stated limits). |
| 3 | `readme_run_option_defaults_equal_the_clap_definition` | The whole options list of `run` in the README (up to the next heading, bold line or code fence, blank lines tolerated) lists every flag in `REQUIRED_README_RUN_FLAGS`, every listed flag exists in clap, and each states the clap default; instance-value and unlimited options must have no clap default. | See the stated limits. |
| 4 | `prose_documents_make_no_unmeasured_claims`, `crate_description_and_help_text_make_no_unmeasured_claims` and `every_checked_text_holds_only_allowed_characters_and_no_html_entities` | The root documents, the pull request template, every file under `docs/adr` (recursive, any extension), the crate description and the clap about and long_about text of the root command and every subcommand. The crate description is `env!("CARGO_PKG_DESCRIPTION")`, so cargo reads the manifest and the gate has no reader of its own. Characters: a text may hold only ASCII and the 19 characters of `ALLOWED_NON_ASCII_CHARACTERS` (U+2013, U+2014, U+2022, U+00A9, U+00C1, U+00E1, U+00ED, U+00E9, U+274C, U+25BC, U+25BA, U+25B2, U+2500, U+2502, U+250C, U+2510, U+2514, U+2518, U+252C). Any other character fails with file, line and code point, so look-alike letters, fullwidth letters, invisible characters, a soft hyphen and a non-breaking hyphen are rejected, not folded. An HTML character entity (named, decimal or hexadecimal) outside code spans and fenced code fails too. Claims: the text is lowercased, hyphens, underscores, en dashes and em dashes are read as spaces, asterisks are removed and whitespace runs collapse; it must then contain none of: a number, optional spaces, `x`, an optional plus sign and then `faster`, `speedup` or `quicker`; `SOTA`; `state of the art`; `production grade`; `subsecond`; `sub second`; `< 1 second`; `<1 second`. A banned word may carry one plural `s`; any other letter or digit touching it makes it a different word. A backtick with no closing backtick of the same length is plain text and exempts nothing. Only this ADR may name the banned words, and only inside backtick code spans; the character and entity rules apply to this ADR as well. | A reworded comparative that is not a listed form, a true figure stated wrongly, and a phrase split by markup other than asterisks and underscores (an HTML tag, a link, a code span outside this ADR). Honest negations such as "no speedup ratio is claimed" pass on purpose. |
| 5 | `every_adr_is_linked_from_architecture` | Every file under `docs/adr`, in any subdirectory and with any extension, is linked from `ARCHITECTURE.md` as a markdown link to `docs/adr/<path>`, with the same letter case, outside HTML comments, fenced code and code spans. An anchor, a title, a leading `./`, angle brackets, a query, spaces inside the parentheses and a reference definition at the start of its own line are accepted. | Whether the ADR is still true. |
| 6 | `ci_workflow_equals_the_text_rendered_from_its_typed_description`, `only_ci_yml_is_a_workflow_and_there_is_no_local_action` and `ci_description_runs_every_required_check_in_order_under_the_required_job_name` | `.github/workflows/ci.yml` equals the text that `render_ci_workflow` renders from `CI_WORKFLOW_DESCRIPTION` in `tests/docs_drift.rs`, line by line. Lines are split at LF, CRLF and a lone CR; trailing whitespace and trailing blank lines are ignored; a tab, a control character or a non-ASCII character anywhere is a violation named with its line and code point. The message names the first differing line. `.github/workflows` holds exactly one file, `ci.yml`, at any depth, and `.github/actions` does not exist. The description itself must run `cargo fmt --check`, `cargo check --verbose`, `cargo test --verbose`, `cargo clippy -- -D warnings` and `cargo build --release --verbose` in that order, under the job name in `REQUIRED_CI_CHECK_NAME`. | A ruleset that stops requiring the job, a workflow configured outside the repository, and what an allowed action does behind its tag (see the stated limits). |
| 7 | `every_relative_markdown_link_resolves_to_an_existing_file` | Every relative markdown link in a shipped document points at an existing file or directory whose every path component has exactly the written letter case (compared with the directory listing, so a case-insensitive file system cannot hide a wrong case). Inline links (destination trimmed, angle brackets accepted) and reference definitions at the start of a line are read; fenced code and code spans are skipped; external links, `//` links and pure anchors are skipped; a trailing anchor or query is stripped; a root-relative link is accepted; links resolve from the linking file. A path that climbs above the repository root fails. | Whether the anchor exists in the target, and the forms named in the stated limits. |
| 8 | `shipped_documents_hold_only_markdown_forms_the_readers_can_read` | In every shipped document, outside fenced code: a code fence opened on a line that starts with a list marker or a block quote marker; a reference definition inside a list item or block quote, or with its destination on the next line; an HTML `href` or `src` attribute outside code spans. The readers of gates 2, 4, 5 and 7 cannot read these three forms, so each fails here with the file, the line and what to write instead. | Other HTML attributes that carry a path (for example `srcset`, `poster`, `action`). |

Matchers have regression tests that feed them the bad input as an inline string, so a loosened matcher fails even when
the repository's own documents are clean. The third review round found ten matchers whose loosening no test noticed;
four of them (three forbidden tokens and the first Unicode hyphen code point) no longer exist, and each of the other six
(the closing fence, the backtick in a fence info string, protocol-relative links, the code span closing run, the fence
character and the word characters) is now failed by a named test when it is edited. That is a statement about those ten,
not a proof for every matcher. Each failure
message names the file to change and how to regenerate it.

Gate 6 states what is allowed instead of listing what is forbidden. The workflow is described by typed constants (the
workflow name, the push branch, the one permission, the one environment variable, the job identifier, the job name, the
runner and an ordered list of steps; each step is a name plus either an action reference, with the single `with` input
the file uses, or a run command) and a renderer writes the canonical text. Every YAML form that the earlier line readers
had to anticipate (a flow mapping, an explicit key, a key in another letter case, a quoted scalar that hides lines, a
lone carriage return, a second job, a job-level key, another runner, an extra input or environment variable) is a
difference from the rendered text and fails. There is no list of forbidden tokens. The cost is that any edit to the
workflow, valid or not, fails until the description in `tests/docs_drift.rs` is edited in the same pull request. That
is the purpose: the diff shows the change and the pull request template asks for the reason. A trailing comment, a quoted
value or a re-indented line is also a difference; write the workflow in the rendered form.

## What breaks a gate and the legitimate way through

- Engine change, loader change, solver or dependency bump, or a new machine: gate 1 will not notice by itself, because
  it compares the README with the stored file. The stored numbers are refreshed on purpose with
  `cargo run --release -- paper-grid --update-readme`; commit `benchmarks/paper-grid.json` and `README.md` together
  (rules in ADR 0001).
- Hand-edited table, or a stored file changed without the README: run
  `cargo run --release -- paper-grid --from-file --update-readme`, which re-renders without running the solver.
- Lint change in `Cargo.toml`: copy the `[lints.*]` tables verbatim into every toml block that quotes them (`AGENTS.md`, `CONTRIBUTING.md`).
- Changed CLI default: update the `(default: ...)` text in the README option list, or revert the default.
- New or renamed file under `docs/adr`: link it from `ARCHITECTURE.md` in visible text.
- A character gate 4 rejects: write it in ASCII. To allow a new character, add it to `ALLOWED_NON_ASCII_CHARACTERS` in the same pull request and give the reason there.
- A form gate 8 rejects: rewrite that line as the message says (fence on its own line, definition at the start of its own line with the destination after it, a markdown link instead of an HTML attribute). The meaning of the line does not change.
- Any change to the CI workflow: edit `.github/workflows/ci.yml` and `CI_WORKFLOW_DESCRIPTION` in `tests/docs_drift.rs` in the same pull request and explain it in the Guard rails section of the pull request. A change of a run command also changes `CI_EXPECTED_RUN_COMMANDS`. A line the renderer cannot write (a new kind of key) needs a new field in the description types and a line in `render_ci_workflow`.
- Renamed CI job: change `job_name` in `CI_WORKFLOW_DESCRIPTION`, `REQUIRED_CI_CHECK_NAME`, `.github/workflows/ci.yml` and the master ruleset's required check in one pull request, with the
  reason in the description. The regression texts derive the job name from the description, so no other constant changes.

A gate is never disabled, skipped or deleted to land a change. A gate that is wrong is fixed in its own pull request
with the reason stated.

## Stated limits

These are known and accepted; none is closed by a gate.

- Options the README does not list, and the defaults of subcommands other than `run`, are not compared with clap.
- Short flags (`-k`, `-s`) are not compared; only long flags are.
- Numbers written in prose outside the paper-grid markers are not compared with the stored file.
- JSON fields that the README table does not render are not claimed there and are not gated.
- The JSON file and the README can be edited together to agree; only a re-run of the benchmark shows that the numbers are real (ADR 0001).
- The crate version in the table header is not compared with `Cargo.toml`.
- A reworded comparative with no listed form (for example "forty times quicker") passes gate 4; the matcher is a tripwire for the listed forms. A banned phrase split by markup other than asterisks and underscores (an HTML tag, a link, a code span outside this ADR) passes too.
- Attribute-level lint overrides in source (`#![allow(...)]`) and caps set outside the workflow (`.cargo/config.toml`, `RUSTFLAGS` in a developer environment) are not read.
- The allowed actions are tags that move: what `actions/checkout@v4`, `dtolnay/rust-toolchain@stable` and `Swatinem/rust-cache@v2` do behind their tags is not read. A weakening made in `ci.yml` and in `CI_WORKFLOW_DESCRIPTION` together (and in `CI_EXPECTED_RUN_COMMANDS` when a run command changes) passes gate 6; the diff in the pull request is the only signal.
- The ruleset is not in the repository. A ruleset that stops requiring the job, or a required workflow configured outside the repository (for example at the organization), is not seen by any test: the ruleset pins the check name, not the file.
- A gate can be switched off without any test failing: `test = false` on a `[[test]]` table of `Cargo.toml`, or a `#![cfg(...)]` attribute on `tests/docs_drift.rs`, makes the file run zero tests and cargo reports success. Only review of that diff catches it.
- Per-argument clap help text is not read by gate 4, only the about and long about text of the commands.
- Gate 7 reads a link destination up to the first closing parenthesis, so a destination with balanced parentheses (`docs/a(1).md`) is reported as broken; it does not decode `%20`; and it reads a prose line that starts with a bracketed word and a colon as a reference definition. A code span that runs over a line break is not read as a code span by gates 4, 5 and 7; the text in it is read as ordinary text, which is stricter than CommonMark.
- Documents outside the listed ones (a new root document, files under `docs` outside `docs/adr`, a second paper-grid marker pair outside the README, a hand-written table outside the markers) are not read by any gate.

## Where a weakened gate becomes visible

- In a pull request, as a diff of `tests/docs_drift.rs` or `.github/workflows/ci.yml`. The pull request template asks
  whether the change touches `.github/workflows`, `tests/docs_drift.rs` or the master ruleset, and why. The repository
  owner is the only person who merges and reviews these diffs.
- For the ruleset, on the repository's ruleset history page, which records every change to the master ruleset.

## Consequences

Documents cannot silently diverge from the code or the stored file on the points above. The gates do not prove the
stored numbers are current; that is the owner's refresh duty under ADR 0001.
