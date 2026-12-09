# ADR 0003: Drift gates between the documents and the code

Status: accepted, 2026-12-06
Owner: the repository owner

## Context

The README used to carry speed and quality figures that no run produced, and a lint block and CLI defaults that had
drifted from `Cargo.toml` and `src/presentation/cli.rs`. Correcting them once (ADR 0001, ADR 0002) does not keep
them correct. Six plain cargo tests in `tests/docs_drift.rs` now fail when a document disagrees with the code or with
the stored benchmark file. They run in the existing CI job `Build, Test & Lint` because that job runs `cargo test`.

The gates compare documents with files in the repository. The stored `benchmarks/paper-grid.json` is pinned to its own
machine and source, and no gate measures anything at run time. A new machine or a slow runner therefore breaks nothing.

## The gates

| # | Test | Covers | Cannot catch |
|---|---|---|---|
| 1 | `readme_paper_grid_table_equals_the_rendering_of_the_stored_file` | The text between the paper-grid markers in `README.md` equals what `render_markdown_table` (the function the CLI uses) renders from `benchmarks/paper-grid.json`. | A stored file that no longer matches the code: the gate compares the README with the file, not the file with a fresh run. Prose outside the markers. |
| 2 | `agents_lint_block_equals_cargo_toml_lint_tables` | The toml block quoted in `AGENTS.md` equals the `[lints.*]` tables of `Cargo.toml`, line by line. | Lint levels set elsewhere (`#![deny]` attributes, `clippy.toml`, CLI flags in CI). |
| 3 | `readme_run_option_defaults_equal_the_clap_definition` | Each `run` option the README lists states the default clap defines; options whose default is the instance value, or that have none, must have no clap default. | Options the README does not list, the `sweep` and `benchmark` commands, and the meaning of a default. |
| 4 | `prose_documents_make_no_unmeasured_claims` | `README.md`, `ARCHITECTURE.md` and `AGENTS.md` contain none of: a number followed by x and faster, speedup or quicker; SOTA; State-of-the-Art; production-grade; sub-second; < 1-second. | Any other wording of the same claim, other files, and a true figure stated wrongly. Honest negations such as "no speedup ratio is claimed" pass on purpose. |
| 5 | `every_adr_is_linked_from_architecture` | Every `.md` file in `docs/adr` is linked from `ARCHITECTURE.md`. | Whether the ADR is still true. |
| 6 | `ci_workflow_keeps_its_test_and_clippy_job_strict` | `.github/workflows/ci.yml` still has the job named `Build, Test & Lint`, that job runs `cargo test` and `cargo clippy` with `-D warnings`, and nothing in the file uses `continue-on-error`. | A step made conditional with `if:`, a changed trigger, or a ruleset that stops requiring the job. |

Each failure message names the file to change and how to regenerate it.

## What breaks a gate and the legitimate way through

- Engine change, loader change, solver or dependency bump, or a new machine: gate 1 will not notice by itself, because
  it compares the README with the stored file. The stored numbers are refreshed on purpose with
  `cargo run --release -- paper-grid --update-readme`; commit `benchmarks/paper-grid.json` and `README.md` together
  (rules in ADR 0001).
- Hand-edited table, or a stored file changed without the README: run
  `cargo run --release -- paper-grid --from-file --update-readme`, which re-renders without running the solver.
- Lint change in `Cargo.toml`: copy the `[lints.*]` tables verbatim into the block in `AGENTS.md`.
- Changed CLI default: update the `(default: ...)` text in the README option list, or revert the default.
- New or renamed ADR: link it from `ARCHITECTURE.md`.
- Renamed CI job: change the job name, the master ruleset's required check and gate 6 in one pull request, with the
  reason in the description.

A gate is never disabled, skipped or deleted to land a change. A gate that is wrong is fixed in its own pull request
with the reason stated.

## Where a weakened gate becomes visible

- In a pull request, as a diff of `tests/docs_drift.rs` or `.github/workflows/ci.yml`. The pull request template asks
  whether the change touches `.github/workflows`, `tests/docs_drift.rs` or the master ruleset, and why. The repository
  owner is the only person who merges and reviews these diffs.
- For the ruleset, on the repository's ruleset history page, which records every change to the master ruleset.

## Consequences

Documents cannot silently diverge from the code or the stored file on the points above. The gates do not prove the
stored numbers are current; that is the owner's refresh duty under ADR 0001.
