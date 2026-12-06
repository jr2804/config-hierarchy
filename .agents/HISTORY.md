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
| 2026-12-06 | Lowered the Python floor to 3.13 (`requires-python`, `abi3-py313`, ty, CI matrix) and limited wheels to Windows x64, Linux x64/arm64 and macOS x64/arm64 | Requested by the user; a smaller matrix to build and support, and one `abi3` wheel per platform covers 3.13 and newer. Verified on CPython 3.13.18. | uncommitted |
| 2026-12-06 | `release.yml` publishes to PyPI through trusted publishing and releases nothing when the HEAD commit message contains `[skip release]` | The PyPI pending publisher for `config-hierarchy` is set up, so no API token is stored; the marker keeps chore- and doc-only pushes from cutting a Calver release. | uncommitted |
| 2026-12-06 | Documentation installs with `uv add` only; `pip` is not mentioned | User preference. | uncommitted |
| 2026-12-06 | Added mise-style system/user/project scopes, parent discovery, hidden/local variants, whole-hierarchy overlay and a Cyclopts doctor CLI | The library should follow mise's discovery model; the doctor needs provenance, which the overlay records; Cyclopts is the explicitly requested CLI framework and supplies typed help and validation without a Rust CLI. This reverses the earlier no-CLI extraction choice. | uncommitted |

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
