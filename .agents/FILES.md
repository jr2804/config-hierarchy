# State file — FILES

Single source of truth for paths, config keys, and naming conventions.
Kept compact — agents hallucinate less when they know where definitions live.

## Pattern

- One file owns each class of definition (paths, config defaults, enums).
- Import from that file. Never hard-code values in other modules.
- Variables that address files get `_file` suffix; directories get `_dir`.

## Project-specific sources of truth

| What                   | Where                                                           | Key names                                       |
| ---------------------- | --------------------------------------------------------------- | ----------------------------------------------- |
| Python wrapper         | `src/config_hierarchy/`                                         | `__init__.py` (public API), `__about__.py` (version), `discovery.py`, `loading.py`, `layers.py` (non-file layers), `errors.py`, `cli.py` (doctor), `_native.pyi` (stub) |
| Rust core              | `crates/config-hierarchy-rs/`                                   | `src/discovery.rs`, `src/loading.rs`, `src/error.rs`, `Cargo.toml` |
| PyO3 binding           | `crates/config-hierarchy-py/`                                   | `src/lib.rs`, `Cargo.toml` (cdylib `_native`)   |
| Workspace metadata     | `Cargo.toml`, `Cargo.lock`                                      | `[workspace.package]` version (stamped at release) |
| User docs              | `docs/`                                                         | `index.md`, `configuration.md`, `reference/api.md` |
| Test suite             | `tests/`                                                        | `test_*.py`, `conftest.py`                      |
| Project metadata       | `pyproject.toml`                                                | `[project]`, `[tool.maturin]`, `[tool.pytest.ini_options]` |
| Linter/formatter       | `ruff.toml`                                                     | Ruff rule selection, line length                |
| Type checker           | `ty.toml`                                                       | ty strictness                                   |
| Markdown linter        | `.config/rumdl.toml`                                            | `line-length`, `flavor`, disabled rules         |
| Tool inventory         | `.agents/TOOLS.md`                                              | CLI tools, MCP servers, skills, mise tasks      |
| mise tasks             | `.config/mise/config.toml` + `.config/mise/conf.d/*.toml`       | `[tasks.dev]`, `[tasks.test]`, ...              |
| Copier answers         | `.copier-answers.yml`                                           | Template version + answers (regenerated)        |
| Pre-commit config      | `.pre-commit-config.yaml`                                       | Hook list                                       |
| Release pipeline       | `.github/workflows/release.yml`                                | `[skip release]` gate, wheel matrix, PyPI trusted publishing |
| CI workflows           | `.github/workflows/ci.yml` (push/PR), `macos.yml` (nightly)    | `fail-fast: false`, macOS kept off the per-push matrix         |

## Naming conventions

- **Repository name** (`project_slug`): kebab-case (`my-project`)
- **Python package** (`package_slug`): snake_case (`my_project`)
- **Layout**: `src/config_hierarchy/`
- **Test files**: `test_<module>.py`
- **Template files** (in source template): `filename.ext.jinja` — the `.jinja`
  suffix is stripped on generation

## Subdirectory

Split detail into `.agents/files/` and list every file here.
