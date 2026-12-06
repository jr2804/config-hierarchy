# State file — TOOLS

Inventory of development-time tools. Describe current usage, not history.

## CLI tools & runtimes

| Tool        | When                              | Purpose                                              |
| ----------- | --------------------------------- | ---------------------------------------------------- |
| `mise`      | Any task, tool, or dependency use | Task runner and tool version manager                |
| `uv`        | Python install, add, run, sync    | Dependency and project management                    |
| `rust`      | Building/testing the native core  | Rust toolchain managed by mise (1.100.1)             |
| `cargo`     | Rust build, test, clippy, fmt     | Rust package manager and task runner                 |
| `maturin`   | Building the Python extension     | PyO3 build backend (uv dev dependency)               |
| `cargo-llvm-cov` | Rust coverage                | 100% Rust line-coverage gate                         |
| `pytest`    | Running tests                     | Test suite with the 100 % coverage gate              |
| `ruff`      | Lint or format Python             | Lint checks and formatter                            |
| `ty`        | Type checking                     | Static type checker                                  |
| `codespell` | Spell checking                    | Catch typos in source and docs                       |
| `rumdl`     | Markdown lint or format           | Markdown linting and formatting                      |
| `pyreorder` | Reordering Python structure       | Structural sorter for modules and classes            |
| `omnidiff`  | Comparing files                   | Content-aware diff for code, images, fonts, archives |
| `rg`        | Searching text or listing files   | Fast recursive search; `rg --files` feeds trees      |
| `tree-cli`  | Showing the file tree             | `rg --files \| tree-cli --fromfile`                  |
| `zensical`  | Building docs                     | Documentation site generator                         |

Prefer `omnidiff` for any comparison between supported files instead of a plain text
diff. Use `omnidiff --headless` for scripts/CI, and `omnidiff git configure` to set it
as Git's difftool.

## MCP servers

None configured.

## Skills

None project-specific. Available agent skills come from the harness.

## Project scripts & tasks

| Command           | Purpose                                            |
| ----------------- | -------------------------------------------------- |
| `mise dev`        | Install dependencies (`uv sync --dev`)             |
| `mise test`       | pytest + cargo test, 100 % Python coverage         |
| `mise test-rust-cov` | Rust core line coverage (100%)                  |
| `mise build`      | Build/install the native extension (`maturin develop`) |
| `mise lint`       | ruff lint (with fixes) + cargo clippy              |
| `mise typecheck`  | ty type check                                      |
| `mise spell`      | codespell over `src/` and `tests/`                 |
| `mise format`     | pyreorder, ruff format, import sorting, cargo fmt  |
| `mise format-md`  | rumdl format over Markdown                         |
| `mise all`        | test, lint, spell, format, format-md, and docs     |
| `mise docs`       | Build the documentation site                       |
| `mise clean`      | Remove build and test artifacts (`cargo clean`)    |
| `uv run config-hierarchy doctor` | Inspect discovered files, settings and overrides |

Split detail into `.agents/tools/` and list every file here.
