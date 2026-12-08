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

## The gates

| # | Test | Covers | Cannot catch |
|---|---|---|---|
| 1 | `readme_paper_grid_table_equals_the_rendering_of_the_stored_file` | `README.md` holds exactly one `paper-grid:start` and one `paper-grid:end` marker, and the text between them equals what `render_markdown_table` (the function the CLI uses) renders from `benchmarks/paper-grid.json`. | A stored file that no longer matches the code: the gate compares the README with the file, not the file with a fresh run. |
| 2 | `every_quoted_lint_block_equals_cargo_toml_lint_tables` | Every fenced toml block that contains a `[lints` table (three or more backticks or tildes, the info string `toml` in any letter case), in every shipped Markdown file, equals the `[lints.*]` tables of `Cargo.toml` line by line; `AGENTS.md` and `CONTRIBUTING.md` must each hold one. | Lint levels set outside the workflow and `Cargo.toml` tables (see the stated limits). |
| 3 | `readme_run_option_defaults_equal_the_clap_definition` | The whole options list of `run` in the README (up to the next heading, bold line or code fence, blank lines tolerated) lists every flag in `REQUIRED_README_RUN_FLAGS`, every listed flag exists in clap, and each states the clap default; instance-value and unlimited options must have no clap default. | See the stated limits. |
| 4 | `prose_documents_make_no_unmeasured_claims` and `crate_description_and_help_text_make_no_unmeasured_claims` | The root documents, the pull request template, every file under `docs/adr` (recursive), the `Cargo.toml` description and the clap about and long_about text of the root command and every subcommand contain none of the banned forms: a number followed by x and faster, speedup or quicker; `SOTA`; `state-of-the-art`; `production-grade`; `sub-second`; `< 1-second`. Hyphens (ASCII and U+2010 to U+2015) count as spaces, the soft hyphen and the zero-width characters U+200B, U+200C, U+200D and U+FEFF are removed, and whitespace runs collapse before matching, so `40x-faster`, `state of the art`, `sub second` and a non-breaking hyphen are caught. The `Cargo.toml` description is read from the `description` key of `[package]`, multi-line values included. A backtick with no closing backtick of the same length is plain text and exempts nothing. Only this ADR may name the banned words, and only inside backtick code spans. | A reworded comparative that is not a listed form, and a true figure stated wrongly. Honest negations such as "no speedup ratio is claimed" pass on purpose. |
| 5 | `every_adr_is_linked_from_architecture` | Every file under `docs/adr`, in any subdirectory and with any extension, is linked from `ARCHITECTURE.md` as a markdown link to `docs/adr/<path>` outside HTML comments and fenced code; an anchor, a title, a leading `./`, angle brackets, a query and a reference-style definition are accepted. | Whether the ADR is still true. |
| 6 | `ci_workflow_equals_its_pinned_copy` and `pinned_ci_workflow_keeps_every_check_strict` | `.github/workflows/ci.yml` equals the copy embedded in `tests/docs_drift.rs` (line endings and trailing whitespace aside). The embedded copy must keep the job name, run exactly `cargo fmt --check`, `cargo check --verbose`, `cargo test --verbose`, `cargo clippy -- -D warnings` and `cargo build --release --verbose` in that order, use no block-scalar `run`, contain none of `if:`, `shell:`, `needs:`, `continue-on-error`, `RUSTFLAGS`, `cap-lints`, `paths`, `paths-ignore`, `branches-ignore`, trigger on `pull_request` without keys and on `push` to master only, and grant only `contents: read`. Every `uses` value must be one of `actions/checkout@v4`, `dtolnay/rust-toolchain@stable` and `Swatinem/rust-cache@v2`; the keys `container`, `services`, `defaults` and `working-directory`, the names `BASH_ENV` and `GITHUB_ENV`, any quoted key, any space before a colon and any block scalar are rejected. The job name must be written unquoted. | A ruleset that stops requiring the job, and a second workflow reporting the same check name. |
| 7 | `every_relative_markdown_link_resolves_to_an_existing_file` | Every relative markdown link in a shipped Markdown file (inline links and reference-style definitions; fenced code, external links and pure anchors skipped; a trailing anchor or query stripped; a link in angle brackets and a root-relative link accepted; resolved from the linking file) points at an existing file. A path that climbs above the repository root fails. | Whether the anchor exists in the target. |

Every matcher has a regression test that feeds it the bad input as an inline string, so a loosened matcher fails even
when the repository's own documents are clean. Each failure message names the file to change and how to regenerate it.

Gate 6 pins the whole file because reading individual lines left room for bypasses (a suffix after a command, a skipped
test, a conditional step, a lint cap through the environment, a block scalar that hides the real command). The pin also
removes one false positive of the line reader, the `- run:` step form, and only for steps that no regression test anchors on (the Cargo Test and Cargo Fmt steps fail either way). A quoted job name is still rejected by the policy: the job name must be written unquoted. The cost is that any edit
to the workflow, valid or not, fails the pin until the copy in `tests/docs_drift.rs` is updated in the same pull request.
That is the purpose: the diff shows the change and the pull request template asks for the reason.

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
- Any change to the CI workflow: update the pinned copy in `tests/docs_drift.rs` in the same pull request and explain it in the Guard rails section of the pull request.
- Renamed CI job: change the job name, the master ruleset's required check and the pinned copy in one pull request, with the
  reason in the description.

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
- A reworded comparative with no listed form (for example "forty times quicker") passes gate 4; the matcher is a tripwire for the listed forms.
- Attribute-level lint overrides in source (`#![allow(...)]`) and caps set outside the workflow (`.cargo/config.toml`, `RUSTFLAGS` in a developer environment) are not read.
- A second workflow that reports the same check name as the required job cannot be seen from a test. It needs the ruleset: the ruleset pins the check name, not the file.
- Open, in the CI workflow: the policy reads the keys and tokens listed under gate 6 and nothing else. It does not read a job-level `permissions` block (a job can grant `contents: write`); it does not notice that the job name line survives as text elsewhere (for example as a `with:` input) while the real job is renamed; it does not read the `with:` inputs of the allowed actions; it reads no environment variable other than the listed names, so a name that changes how cargo or rustc behave passes; and it does not read what the allowed actions do, because `@v4`, `@stable` and `@v2` are tags that move. For each of these, once `.github/workflows/ci.yml` and the pinned copy are edited together, the pin diff in the pull request is the only signal.
- A gate can be switched off without any test failing: `test = false` on a `[[test]]` table of `Cargo.toml`, or a `#![cfg(...)]` attribute on `tests/docs_drift.rs`, makes the file run zero tests and cargo reports success. Only review of that diff catches it.
- Look-alike letters from another alphabet, HTML entities, a soft hyphen standing in for a space, a plural such as a banned word with an added `s`, `40x+`, emphasis inside a phrase and reworded claims pass gate 4.
- Per-argument clap help text is not read by gate 4, only the about and long about text of the commands.
- HTML links (`href`, `src`) are not read by gate 7, and documents outside the listed ones (a new root document, files under `docs` outside `docs/adr`, a second paper-grid marker pair outside the README, a hand-written table outside the markers) are not read by any gate.

## Where a weakened gate becomes visible

- In a pull request, as a diff of `tests/docs_drift.rs` or `.github/workflows/ci.yml`. The pull request template asks
  whether the change touches `.github/workflows`, `tests/docs_drift.rs` or the master ruleset, and why. The repository
  owner is the only person who merges and reviews these diffs.
- For the ruleset, on the repository's ruleset history page, which records every change to the master ruleset.

## Consequences

Documents cannot silently diverge from the code or the stored file on the points above. The gates do not prove the
stored numbers are current; that is the owner's refresh duty under ADR 0001.
