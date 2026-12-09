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
Markdown spelling that the list did not know. Where a reader cannot understand a form that gate 8 lists, the gate fails
with a message that names the file, the line and what to write instead. The readers are line readers, not a CommonMark
parser: a form that is neither listed under gate 8 nor read correctly by them can still pass (see the stated limits).

## The gates

| # | Test | Covers | Cannot catch |
|---|---|---|---|
| 1 | `readme_paper_grid_table_equals_the_rendering_of_the_stored_file` | `README.md` holds exactly one `paper-grid:start` and one `paper-grid:end` marker, and the text between them equals what `render_markdown_table` (the function the CLI uses) renders from `benchmarks/paper-grid.json`. | A stored file that no longer matches the code: the gate compares the README with the file, not the file with a fresh run. |
| 2 | `every_quoted_lint_block_equals_cargo_toml_lint_tables` | Every fenced toml block that contains a lints table, in every shipped document (the root documents, the pull request template and every file under `docs/adr`, whatever its extension), equals the `[lints.*]` tables of `Cargo.toml` line by line. A lints table is a header whose name starts with `lints`, spaces inside the brackets allowed. The fence is three or more backticks or tildes, and the first word of its info string, split at spaces and commas, is `toml` in any letter case. `AGENTS.md` and `CONTRIBUTING.md` must each hold one. A document that gate 8 reports is skipped here, so one cause gives one message. | Lint levels set outside the workflow and `Cargo.toml` tables (see the stated limits). |
| 3 | `readme_run_option_defaults_equal_the_clap_definition` | The whole options list of `run` in the README (up to the next heading, bold line or code fence, blank lines tolerated) lists every flag in `REQUIRED_README_RUN_FLAGS`, every listed flag exists in clap, and each states the clap default; instance-value and unlimited options must have no clap default. | See the stated limits. |
| 4 | `prose_documents_make_no_unmeasured_claims`, `crate_description_and_help_text_make_no_unmeasured_claims` and `every_checked_text_holds_only_allowed_characters_and_no_html_entities` | The root documents, the pull request template, every file under `docs/adr` (recursive, any extension), the crate description and every help text of the clap command tree: about and long about, before and after help in both forms, and the help and long help of every argument. The crate description is `env!("CARGO_PKG_DESCRIPTION")`, so cargo reads the manifest and the gate has no reader of its own. Characters: a text may hold printable ASCII (U+0020 to U+007E), the line feed and the characters of `ALLOWED_NON_ASCII_CHARACTERS`. A tab, a carriage return, any other control character (including backspace and delete) and every other non-ASCII character fails with file, line and code point. Each allowed letter has an ASCII fold in `ASCII_FOLDS_OF_ALLOWED_LETTERS`, applied before the claim matcher runs, so an accented look-alike of a banned word is caught; a test fails when an allowed letter has no fold. An HTML character entity (named, decimal or hexadecimal) outside code spans and fenced code fails too. Claims: the text is lowercased, hyphens, underscores, en dashes and em dashes are read as spaces, asterisks are removed and whitespace runs collapse; it must then contain none of: a number, optional spaces, `x`, an optional plus sign and then `faster`, `speedup` or `quicker`; `SOTA`; `state of the art`; `production grade`; `subsecond`; `sub second`; `< 1 second`; `<1 second`. A banned word may carry one plural `s`; any other letter or digit touching it makes it a different word. A backtick with no closing backtick of the same length is plain text and exempts nothing. Only this ADR may name the banned words, and only inside backtick code spans; the character and entity rules apply to this ADR as well. | A reworded comparative that is not a listed form, a true figure stated wrongly, a phrase split by markup other than asterisks and underscores (an HTML tag, a link, a code span outside this ADR), a base letter followed by a combining mark, and the Cargo keywords (see the stated limits). Honest negations such as "no speedup ratio is claimed" pass on purpose. |
| 5 | `every_adr_is_linked_from_architecture` | Every file under `docs/adr`, in any subdirectory and with any extension, is linked from `ARCHITECTURE.md` as a visible markdown link to `docs/adr/<path>`, with the same letter case. A visible link is an inline link that has link text and is not an image, or a reference definition that a visible reference uses, outside HTML comments, fenced code and code spans. An anchor, a title, a leading `./`, angle brackets, a query, spaces inside the parentheses and a reference definition at the start of its own line are accepted. A document that gate 8 reports is skipped here. | Whether the ADR is still true. |
| 6 | `ci_workflow_equals_the_text_rendered_from_its_typed_description`, `every_field_of_the_ci_description_holds_only_allowed_forms`, `only_ci_yml_is_a_workflow_and_there_is_no_local_action` and `ci_description_runs_every_required_check_in_order_under_the_required_job_name` | `.github/workflows/ci.yml` equals the text that `render_ci_workflow` renders from `CI_WORKFLOW_DESCRIPTION` in `tests/docs_drift.rs`, line by line. Lines are split at LF, CRLF and a lone CR; trailing whitespace and trailing blank lines are ignored; a tab, a control character or a non-ASCII character anywhere is a violation named with its line and code point. The message names the first differing line. Every field of the description is checked: printable ASCII on one line; a name (workflow, job, step) starts with a letter or digit and holds no colon, hash, quote, brace, bracket or backtick; the other fields hold letters, digits and `- _ . /` (the components list also a comma and a space); an action reference equals one entry of `ALLOWED_ACTION_REFERENCES`; a run command starts with `cargo ` and holds none of the semicolon, ampersand, pipe, greater-than, less-than and dollar characters and no backtick. Among the files of `.github/workflows` only `.yml` and `.yaml` files count, and exactly one may exist, `ci.yml`, at any depth; `.github/actions` does not exist. The description itself must run `cargo fmt --check`, `cargo check --verbose`, `cargo test --verbose`, `cargo clippy -- -D warnings` and `cargo build --release --verbose` in that order, under the job name in `REQUIRED_CI_CHECK_NAME`. | A ruleset that stops requiring the job, a workflow configured outside the repository, what an allowed action does behind its tag, a local action in another directory, and a change made in the workflow and the constants together (see the stated limits). |
| 7 | `every_relative_markdown_link_resolves_to_an_existing_file` | Every relative markdown link in a shipped document points at an existing file or directory whose every path component has exactly the written letter case (compared with the directory listing, so a case-insensitive file system cannot hide a wrong case). A destination that ends with a slash must be a directory. Inline links and images (destination trimmed, angle brackets accepted) and reference definitions at the start of a line are read, whether or not they render; fenced code, code spans and HTML comments are skipped; external links, `//` links and pure anchors are skipped; a trailing anchor or query is stripped; a root-relative link is accepted; links resolve from the linking file. A path that climbs above the repository root fails. A document that gate 8 reports is skipped here. | Whether the anchor exists in the target, and the forms named in the stated limits. |
| 8 | `shipped_documents_hold_only_markdown_forms_the_readers_can_read` | In every shipped document, outside fenced code and HTML comments: a line indented four or more spaces whose nearest earlier less-indented line is not a list item (indented code); a code fence opened on a line that starts with a list marker or a block quote marker; a reference definition inside a list item or block quote, or with its destination on the next line; a raw HTML tag outside code spans (a less-than sign, an optional slash, a letter, and a name that ends at a space, a greater-than sign or the end of the line); a backslash before a backtick, a bracket or a parenthesis outside code spans. The readers of gates 2, 4, 5 and 7 do not read these forms the way a Markdown renderer does, so each fails here with the file, the line and what to write instead (a fenced block, a fence on its own line, a definition at the start of its own line, Markdown instead of a tag, no backslash). | Every form that is not in this list and that the readers misread (see the stated limits). |

Matchers have regression tests that feed them the bad input as an inline string, so a loosened matcher fails even when
the repository's own documents are clean. The fourth review round ran 118 single-condition mutations of the matchers
and the scope lists; each of the 17 matcher-level survivors, and each loosened scope list, fails a named test when its mutation is applied
again. The mutations of the matchers added since were not run. That is a statement about those mutations, not a proof for
every matcher.
A gate failure names the file and what to change; the tests assert that for gates 4 and 8 and for the workflow
comparison, and the other messages are written to the same form without a test of their wording.

Gate 6 states what is allowed instead of listing what is forbidden. The workflow is described by typed constants (the
workflow name, the push branch, the one permission, the one environment variable, the job identifier, the job name, the
runner and an ordered list of steps; each step is a name plus either an action reference, with the single `with` input
the file uses, or a run command) and a renderer writes the canonical text. The fields are plain text, so the field checks
above keep a field from carrying a second line, an unlisted action or a chained command. Every YAML form that the earlier
line readers had to anticipate (a flow mapping, an explicit key, a key in another letter case, a quoted scalar that hides
lines, a lone carriage return, a second job, a job-level key, another runner, an extra input or environment variable) is
a difference from the rendered text and fails when it is written in `ci.yml` alone. There is no list of forbidden tokens.
Any edit to the workflow fails until the description in `tests/docs_drift.rs` is edited in the same pull request: the diff
shows the change and the pull request template asks for the reason. An edit made in both places passes when it keeps the
forms above; the regression texts are built from the rendered text of the description, so a new action tag, another
runner, a renamed step, another workflow name, another colour setting or another push branch does not break them (a test
makes each of those edits and runs every regression text against the result). A trailing comment, a quoted value or a
re-indented line is a difference from the rendered text; write the workflow in the rendered form.

## What breaks a gate and the legitimate way through

- Engine change, loader change, solver or dependency bump, or a new machine: gate 1 will not notice by itself, because
  it compares the README with the stored file. The stored numbers are refreshed on purpose with
  `cargo run --release -- paper-grid --update-readme`; commit `benchmarks/paper-grid.json` and `README.md` together
  (rules in ADR 0001).
- Hand-edited table, or a stored file changed without the README: run
  `cargo run --release -- paper-grid --from-file --update-readme`, which re-renders without running the solver.
- Lint change in `Cargo.toml`: copy the `[lints.*]` tables verbatim into every toml block that quotes them (`AGENTS.md`, `CONTRIBUTING.md`).
- Changed CLI default: update the `(default: ...)` text in the README option list, or revert the default.
- New or renamed file under `docs/adr`: link it from `ARCHITECTURE.md` with an inline link that has link text, in visible text (not an image, not a comment, not a definition that nothing uses).
- A new Markdown file in the repository root: add it to `SHIPPED_ROOT_DOCUMENT_PATHS` in `tests/docs_drift.rs` in the same pull request.
- A character gate 4 rejects: write it in printable ASCII. To allow a new character, add it to `ALLOWED_NON_ASCII_CHARACTERS` in the same pull request and give the reason there; a letter also needs its ASCII fold in `ASCII_FOLDS_OF_ALLOWED_LETTERS`, and a test names the letter that lacks one. No test pins the size of the list or the rejection of a particular character.
- A form gate 8 rejects: rewrite that line as the message says (a fenced block instead of indented code, a fence on its own line, a definition at the start of its own line with the destination after it, Markdown or a code span instead of an HTML tag, no backslash before a backtick, bracket or parenthesis). The meaning of the line does not change.
- Any change to the CI workflow: edit `.github/workflows/ci.yml` and `CI_WORKFLOW_DESCRIPTION` in `tests/docs_drift.rs` in the same pull request and explain it in the Guard rails section of the pull request. A new action, or a new tag of an allowed one, also changes `ALLOWED_ACTION_REFERENCES`. A change of a run command also changes `CI_EXPECTED_RUN_COMMANDS`. A line the renderer cannot write (a new kind of key) needs a new field in the description types and a line in `render_ci_workflow`. The regression texts read their anchors from the description, so no other constant changes.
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
- The help text of a possible value of an argument is not read by gate 4. The Cargo keywords cannot be read from the environment the way the description can, so a banned word in `keywords` of `Cargo.toml` passes.
- A decomposed accented letter (a base letter followed by a combining mark, which some macOS file names produce) fails gate 4 with the code point of the mark; write the precomposed letter or ASCII. The fold applies to the precomposed letters of the allow-list only, so a combining mark is never read through a fold.
- Attribute-level lint overrides in source (`#![allow(...)]`) and caps set outside the workflow (`.cargo/config.toml`, `RUSTFLAGS` in a developer environment) are not read.
- The allowed actions are tags that move: what the actions of `ALLOWED_ACTION_REFERENCES` do behind their tags is not read. A weakening made in `ci.yml` and in `CI_WORKFLOW_DESCRIPTION` together (and in `CI_EXPECTED_RUN_COMMANDS` when a run command changes, and in `ALLOWED_ACTION_REFERENCES` when an action changes) passes gate 6 whenever it keeps the field forms; for example a permission value, a different allowed action or a local action in a directory other than `.github/actions`. Only review of the diff catches it, and the field checks do not replace that review.
- The ruleset is not in the repository. A ruleset that stops requiring the job, or a required workflow configured outside the repository (for example at the organization), is not seen by any test: the ruleset pins the check name, not the file.
- A gate can be switched off without any test failing: `test = false` on a `[[test]]` table of `Cargo.toml`, a `#![cfg(...)]` attribute on `tests/docs_drift.rs`, or an `#[ignore]` attribute on a test makes the file run zero tests, or skip the test, and cargo reports success (it prints the number of ignored tests). Only review of that diff catches it.
- Gate 7 reads a link destination up to the first closing parenthesis, so a destination with balanced parentheses (`docs/a(1).md`) is reported as broken; it does not decode `%20`; and it reads a prose line that starts with a bracketed word and a colon as a reference definition. A code span that runs over a line break is not read as a code span by gates 4, 5 and 7; the text in it is read as ordinary text, which is stricter than CommonMark.
- The readers are line readers, not a CommonMark parser. Gate 8 rejects the forms listed under it; a form that is neither listed there nor read correctly can still pass. In the other direction gate 8 reports more than a renderer would: a less-than sign directly before a letter outside a code span (prose about generics, for example) is read as a tag, and a line indented four spaces after an unindented paragraph is read as code even where a renderer continues the paragraph. Write those in a code span or a fenced block.
- Directory walks do not read names that start with a dot or end with a tilde, so a workflow, an ADR or a document stored under such a name is not read.
- Documents outside the listed ones (files under `docs` outside `docs/adr`, a second paper-grid marker pair outside the README, a hand-written table outside the markers) are not read by any gate. A new Markdown file in the repository root fails a test until it is added to the list.

## Where a weakened gate becomes visible

- In a pull request, as a diff of `tests/docs_drift.rs` or `.github/workflows/ci.yml`. The pull request template asks
  whether the change touches `.github/workflows`, `tests/docs_drift.rs` or the master ruleset, and why. The repository
  owner is the only person who merges and reviews these diffs.
- For the ruleset, on the repository's ruleset history page, which records every change to the master ruleset.

## Consequences

Documents cannot silently diverge from the code or the stored file on the points above. The gates do not prove the
stored numbers are current; that is the owner's refresh duty under ADR 0001.
