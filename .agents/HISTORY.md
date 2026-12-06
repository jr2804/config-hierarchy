# State file — HISTORY

The one state file that may reference the past. Record decisions that are costly to
rediscover; leave routine history to Git.

## Format

| Date       | Decision   | Rationale   | Git ref          |
| ---------- | ---------- | ----------- | ---------------- |
| YYYY-MM-DD | [describe] | [why]       | [commit hash/tag] |
| 2026-12-05 | Extracted from skillsets-mcp into a standalone copier-uv-plus project (no CLI, Calver releases) | The hierarchy is generic and publishable on its own; skillsets-mcp keeps a workspace copy until the PyPI package exists | eba79eb |
| 2026-12-05 | Made the Rust core canonical and kept Python as a thin PyO3 wrapper; releases stamp Calver into `[workspace.package] version` and build `abi3` wheels | No reusable crate matched discovery + `conf.d` + first-definition provenance; one Rust core serves Rust and Python without a second implementation. `config-hierarchy` is taken on crates.io, so publish as `config-hierarchy-rs`. Stamping replaces the former no-version-in-repo rule. | uncommitted |
| 2026-12-05 | Rust core dependencies are limited to `toml` (with `preserve_order`) and `indexmap`; the binding adds `pyo3`; tests use `tempfile` | Minimal dependency surface. `toml` parses and preserves table order; `indexmap` keeps first-definition order; no existing framework matched the required semantics. | uncommitted |
| 2026-12-06 | Added mise-style system/user/project scopes, parent discovery, hidden/local variants and a whole-hierarchy overlay | The library should follow mise's discovery model; the doctor needs provenance, which the overlay records. | uncommitted |
| 2026-12-06 | Added a Cyclopts doctor CLI that reports the discovered files, the values they set and the values they override | Cyclopts is the explicitly requested CLI framework and supplies typed help and validation without a Rust CLI. This reverses the earlier no-CLI extraction choice. | uncommitted |

## Record

- Architectural decisions and breaking changes.
- Tooling and platform choices, including the alternative that lost.
- Rejected approaches and the reason.

## Do not record

- Routine commits, session activity, or routine notes.
- Anything obvious from Git or current state files.

## Archiving

When this file grows too large, archive older entries to `.agents/history/` and leave
a pointer here. When work lands, consolidate its plan into
`.agents/history/<YYYY-MM-DD-plan-name>.md` and link it from the decision.
