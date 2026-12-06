# State file — HISTORY

The one state file that may reference the past. Record decisions that are costly to
rediscover; leave routine history to Git.

## Format

| Date       | Decision   | Rationale   | Git ref          |
| ---------- | ---------- | ----------- | ---------------- |
| YYYY-MM-DD | [describe] | [why]       | [commit hash/tag] |
| 2026-12-05 | Extracted from skillsets-mcp into a standalone copier-uv-plus project (no CLI, Calver releases) | The hierarchy is generic and publishable on its own; skillsets-mcp keeps a workspace copy until the PyPI package exists | eba79eb |
| 2026-12-05 | Made the Rust core canonical and kept Python as a thin PyO3 wrapper; releases stamp Calver into `[workspace.package] version` and build `abi3` wheels | No reusable crate matched discovery + `conf.d` + first-definition provenance; one Rust core serves Rust and Python without a second implementation. `config-hierarchy` is taken on crates.io, so publish as `config-hierarchy-rs`. Stamping replaces the former no-version-in-repo rule. | ec4cf8c |
| 2026-12-05 | Rust core dependencies are limited to `toml` (with `preserve_order`) and `indexmap`; the binding adds `pyo3`; tests use `tempfile` | Minimal dependency surface. `toml` parses and preserves table order; `indexmap` keeps first-definition order; no existing framework matched the required semantics. | ec4cf8c |
| 2026-12-06 | Lowered the Python floor to 3.13 (`requires-python`, `abi3-py313`, ty, CI matrix) and limited wheels to Windows x64, Linux x64/arm64 and macOS x64/arm64 | Requested by the user; a smaller matrix to build and support, and one `abi3` wheel per platform covers 3.13 and newer. Verified on CPython 3.13.18. | d36c757 |
| 2026-12-06 | `release.yml` publishes to PyPI through trusted publishing and releases nothing when the HEAD commit message contains `[skip release]` | The PyPI pending publisher for `config-hierarchy` is set up, so no API token is stored; the marker keeps chore- and doc-only pushes from cutting a Calver release. | d36c757 |
| 2026-12-06 | Documentation installs with `uv add` only; `pip` is not mentioned | User preference. | d36c757 |
| 2026-12-06 | Added mise-style system/user/project scopes, parent discovery, hidden/local variants, whole-hierarchy overlay and a Cyclopts doctor CLI | The library should follow mise's discovery model; the doctor needs provenance, which the overlay records; Cyclopts is the explicitly requested CLI framework and supplies typed help and validation without a Rust CLI. This reverses the earlier no-CLI extraction choice. | ec4cf8c |
| 2026-12-06 | `load()` keeps the value of the first file: the first file in the list has the highest precedence, later definitions are reported as overridden | The rule is the opposite of the usual last-wins layering convention and was not inferable from the signature, so it is now part of the documented contract. | 21e4a81 |
| 2026-12-06 | Every project file keeps its own variant group: the local variants of a file outrank its shared file, not the shared files of the other project files | The README and the downstream tools describe the rule per file. mise groups the whole directory, which let the hidden variant of a later file outrank the shared file of an earlier one. The `conf.d` fragments keep their documented alphabetical rule. | 4fddea2 |
| 2026-12-06 | `for_app()` takes `search_parents` and an optional `system_root`; the Rust core gains `.without_system_dir()` | A downstream tool needs a project-and-user-only layout and should not have to rebuild the `.config/<name>` convention by hand. The defaults stay unchanged. | a53078a |
| 2026-12-06 | `doctor --project-file` adds to the default project files instead of replacing them, and the requested files come first | The flag was documented as an addition, and the first file has the highest precedence. | 146202f |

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
