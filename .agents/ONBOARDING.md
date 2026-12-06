# State file — ONBOARDING

Read this when starting a new session. After first read, only revisit when
project structure or tooling changes significantly.

## Project

Discover, merge and overlay a layered TOML configuration hierarchy. Full docs at `README.md` or `docs/`.

## Quick start

```bash
mise dev        # install dependencies and build the native extension
mise test       # pytest + cargo test with coverage
mise lint       # ruff + clippy
mise typecheck  # ty
mise spell      # codespell
mise format     # pyreorder + ruff format + isort + cargo fmt
mise all        # test + lint + spell + format + format-md + docs
```

## Entry points (read these first)

| File / Section | Why |
| -------------- | --- |
| `AGENTS.md` | Root rail — rules + `.agents/` index |
| `.agents/POLICIES.md` | Boundaries, priorities, verification |
| `.agents/FILES.md` | Source-of-truth locations for this package |
| `.agents/TOOLS.md` | Tool and task inventory |
| `pyproject.toml` | Python metadata, maturin config, pytest config |
| `Cargo.toml` | Rust workspace, shared version and Rust settings |
| `.copier-answers.yml` | Template answers (regenerated on `copier update`) |

## Layout

- **`src/config_hierarchy/`** — thin Python wrapper over the native module; `cli.py` is the doctor command
- **`crates/config-hierarchy-rs/`** — Rust core (discovery, loading, errors)
- **`crates/config-hierarchy-py/`** — PyO3 binding (`_native`)
- **`tests/`** — pytest suite (100% coverage gate)
- **`docs/`** — Zensical / MkDocs Material documentation, including the configuration guide
- **`.config/mise/`** — task runner config (`config.toml` + `conf.d/` fragments)

## Where to dig deeper

- `docs/configuration.md` — scopes, local files, overlay and the doctor CLI
- `docs/` — user-facing documentation
- `.agents/HISTORY.md` — past decisions and rationale
- Source-tree AGENTS.md files — local contracts for each area

## Available tools

No MCP dev-features enabled. See `.copier-answers.yml` for template answers.
