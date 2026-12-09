## What and why

<!-- One or two sentences. -->

## Checklist

- [ ] `cargo check`, `cargo test` and `cargo clippy -- -D warnings` pass locally
- [ ] Docs gates pass (`cargo test --test docs_drift`); a failure message names the file to change
- [ ] Solver or instance loader changed: benchmark re-run with `paper-grid --update-readme`, and `benchmarks/paper-grid.json` and `README.md` committed together (see [ADR 0001](../docs/adr/0001-benchmark-protocol.md))
- [ ] Linear issue linked (for example PER-123)

## Guard rails

Does this PR change `.github/workflows`, `tests/docs_drift.rs` or the master ruleset? If yes, say why:

<!-- A weakened gate must be visible and justified here. A gate is never disabled or deleted to land a change. -->
