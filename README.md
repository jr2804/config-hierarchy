# Config Hierarchy

> Discover, merge and overlay a layered TOML configuration hierarchy.

<!-- BANNER: 21:9 hero image, centered, width=100% -->

<p align="center">
  <a href="https://pypi.org/project/config-hierarchy/"><img alt="PyPI" src="https://img.shields.io/pypi/v/config-hierarchy.svg"></a>
  <a href="#"><img alt="Python 3.13+" src="https://img.shields.io/badge/python-3.13%2B-3776ab?logo=python"></a>
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/badge/license-MIT-green.svg"></a>
  <a href="https://github.com/jr2804/config-hierarchy/actions"><img alt="CI" src="https://github.com/jr2804/config-hierarchy/actions/workflows/ci.yml/badge.svg"></a>
  <a href="https://jr2804.github.io/config-hierarchy/"><img alt="Docs" src="https://img.shields.io/badge/docs-jr2804.github.io-teal"></a>
</p>

## Contents

- [What problem does this solve?](#what-problem-does-this-solve)
- [Install](#install)
- [Layout](#layout)
- [Merge order in practice](#merge-order-in-practice)
- [Local files and gitignore](#local-files-and-gitignore)
- [Python usage](#python-usage)
- [Doctor CLI](#doctor-cli)
- [Rust usage](#rust-usage)
- [Development](#development)
- [License](#license)

## What problem does this solve?

Almost every developer tool needs the same shape: a setting that applies to the whole
machine, one that overrides it for a single user, and one that overrides that again for
a single project. mise reads `/etc/mise/`, `~/.config/mise/` and a `mise.toml` (or
`.config/mise.toml`) in the working directory and every parent of it; Cargo layers
`~/.cargo/config.toml` under a `config.toml` found by walking up from the working
directory. The scopes differ, the shape does not:

- a machine-wide layer under `/etc/<app>/`,
- a per-user layer under `~/.config/<app>/`,
- project files — `<app>.toml`, `.config/<app>.toml` and `.config/<app>/config.toml` —
  collected from the filesystem root down to the working directory,
- local overrides (`<app>.local.toml` and hidden variants) and `conf.d` fragments inside
  every one of those layers.

Each tool writes the same three pieces itself: the search that decides which files count
and in what order, the TOML parsing, and the merge. The merge is the part that is easy
to get subtly wrong — a deep merge has to combine tables key by key, let one value win,
and still be able to say *which file* that value came from. That last part is what turns
a support question into an answer: "why is `node` 22 here?"

This library is those three pieces, once. It finds the existing files in precedence
order, parses them, and merges their tables while keeping the origin of every
definition — so a CLI can print not only the winning value but every definition it
overrode. It knows files and tables, never your application's sections: which keys
exist, what they mean, and whether a duplicate is fatal stays in the caller.

The core is written in Rust and exposed to Python through PyO3; the Python API below
ships as prebuilt `abi3` wheels for Python 3.13+ on Windows x64, Linux x64 and arm64,
and macOS x64 and arm64. A free-threaded CPython needs its own wheel, because
the limited API has no free-threaded variant yet, so `cp314-cp314t` and
`cp315-cp315t` wheels are published for the same platforms.

## Install

Python:

```bash
uv add config-hierarchy
```

Rust — the crate is not published to crates.io yet, so depend on the repository:

```bash
cargo add config-hierarchy-rs --git https://github.com/jr2804/config-hierarchy
```

## Layout

`Hierarchy.for_app("myapp")` is the ready-made mise-style layout:

| Scope   | Location                                                                 |
| ------- | ------------------------------------------------------------------------ |
| Project | `myapp.toml`, `.config/myapp.toml`, `.config/myapp/config.toml`           |
| Project | the same paths in every parent directory up to the filesystem root        |
| User    | `~/.config/myapp/config.toml`                                             |
| System  | `/etc/myapp/config.toml`                                                  |

Each config directory also reads `conf.d/*.toml`. Starting in the working directory,
the named project files are checked, then the configured project directories in the
order given; the same group is checked in each parent up to the filesystem root. The
user directories follow, then the system directories. A closer project ancestor wins
over a farther one; within one ancestor, the named project files win over every
project directory.

`for_app()` configures one directory per scope. Construct `Hierarchy` with
`project_dirs=(...), user_dirs=(...), system_dirs=(...)` to search several
directories per scope; named project files still rank above all of them.

The user scope follows `XDG_CONFIG_HOME` when the variable names an absolute path:
the user config is read from `<XDG_CONFIG_HOME>/<name>/` instead of
`~/.config/<name>/`.

Inside one directory, a local variant outranks the shared file it belongs to:

```text
.myapp.local.toml   highest
myapp.local.toml
.myapp.toml
myapp.toml          lowest
```

The rule is per file: every configured file keeps its own group, so the shared file
of the first configured file outranks the local variants of the second one.

The same rule applies to `config.toml` and to fragments in `conf.d`. Fragments are
sorted by name so the alphabetically last fragment wins; the local variant stays in
its fragment's slot, above the shared file it belongs to.

## Merge order in practice

Four files across the three scopes are enough to show the whole model:

```text
project/myapp.toml                      # project file, closest to the code
project/.config/myapp/conf.d/20-build.toml
home/.config/myapp/config.toml          # the user scope
etc/myapp/config.toml                   # the machine-wide scope
```

```toml
# project/myapp.toml
theme = "dark"

[tools]
python = "3.13"
```

```toml
# project/.config/myapp/conf.d/20-build.toml
[tools]
node = "22"
```

```toml
# home/.config/myapp/config.toml
theme = "light"

[tools]
python = "3.12"
node = "20"

[paths]
cache = "cache"
```

```toml
# etc/myapp/config.toml
theme = "system"

[paths]
cache = "/var/cache/myapp"
log = "/var/log/myapp"
```

`discover()` returns exactly those four paths, closest first, and `overlay()` turns them
into one table where every value still remembers where it came from:

| Setting        | Value              | Defined in                                   | Overrode              |
| -------------- | ------------------ | -------------------------------------------- | --------------------- |
| `theme`        | `"dark"`           | `project/myapp.toml`                         | `"light"`, `"system"` |
| `tools.python` | `"3.13"`           | `project/myapp.toml`                         | `"3.12"`              |
| `tools.node`   | `"22"`             | `project/.config/myapp/conf.d/20-build.toml` | `"20"`                |
| `paths.cache`  | `"cache"`          | `home/.config/myapp/config.toml`             | `"/var/cache/myapp"`  |
| `paths.log`    | `"/var/log/myapp"` | `etc/myapp/config.toml`                      | —                     |

Three things fall out of that table:

- `[tools]` is deep-merged, not replaced. The project file sets `python` without
  clearing the `node` the lower layers defined, and the `conf.d` fragment sets `node`
  without touching `python`.
- The project file's group outranks the project directory's group, so `tools.python`
  comes from `myapp.toml` even though `conf.d/20-build.toml` sits beside it.
- `paths.cache` wins in the user scope because the user scope is closer than the system
  scope — and its relative value `cache` is resolved against `home/.config/myapp/`,
  the directory of the file that declared it, not against the working directory.

The same result, as code:

```python
from pathlib import Path
from config_hierarchy import Hierarchy, load

hierarchy = Hierarchy.for_app("myapp", system_root=Path("etc"), search_parents=False)
paths = hierarchy.discover(cwd=Path("project"), home=Path("home"))
overlay = load(paths).overlay()

overlay.data["tools"]["node"]          # "22"
overlay.resolve_paths(["paths.cache"]) # {"paths.cache": Path("home/.config/myapp/cache")}
for setting in overlay.settings:        # and, for every value, where it came from
    print(setting.key, setting.value, setting.path)
```

## Local files and gitignore

Local and hidden variants are for machine-specific values: editor paths, credentials,
ports, or anything that must not be committed. Add the variants your application
uses to `.gitignore`; never commit them:

```gitignore
myapp.local.toml
.myapp.toml
.myapp.local.toml
config.local.toml
.config.toml
.config.local.toml
conf.d/*.local.toml
conf.d/.*.toml
conf.d/.*.local.toml
```

## Python usage

```python
from config_hierarchy import Hierarchy, load

hierarchy = Hierarchy.for_app("myapp")
paths = hierarchy.discover()          # existing files, closest first
merged = load(paths)

groups, duplicates = merged.tables("groups")      # first definition kept
skillset, overridden = merged.single("skillset")  # closest definition wins

overlay = merged.overlay()
print(overlay.data["tools"]["node"])
for setting in overlay.settings:
    print(setting.key, setting.value, setting.path)
    for old in setting.overridden:
        print("  was", old.value, "from", old.path)
```

- `Hierarchy.discover()` returns the files that exist, in precedence order.
- `Hierarchy.for_app()` takes `search_parents=False` and `system_root=None` for a
  project-and-user-only layout.
- A custom `Hierarchy` accepts several directories per scope
  (`project_dirs`, `user_dirs`, `system_dirs`); they are searched in order, after
  the named project files. The first directory is the write target. Earlier
  releases used singular `project_dir`/`user_dir`/`system_dir` fields.
- `Hierarchy.locations()` returns every candidate, including missing files and its
  `scope`/`local`/`dropin` flags; the doctor CLI uses it.
- `Hierarchy.expand()` expands explicit files or directories (`config.toml`, its
  local variants, sibling `*.toml`, then `conf.d/*.toml`).
- `Hierarchy.writable_location(scope)` names the file a write belongs in, so the
  write target and the read precedence cannot drift apart.
- `env_layer()` and `cli_layer()` build a layer that does not come from a file,
  with the reserved origin path `<env:PREFIX>` or `<cli:NAME>`.
- `load(paths)` reads the files in the given order; the first file has the highest
  precedence, so a key that several files set keeps the value of the first one and
  every later definition is reported as overridden. Only TOML is supported: a file
  with another extension is rejected with the format in the message.
- `load(paths, interpolate=True)` replaces the `${VAR}` placeholders of the string
  values with the value of the environment variable. The placeholder has to be a
  quoted string, so the result is always a string.
- `MergedConfig.tables()` merges named tables and reports duplicates with both
  origins instead of silently overriding them.
- `MergedConfig.single()` returns the highest-precedence table plus every
  overridden definition.
- `MergedConfig.overlay()` deep-merges the whole hierarchy. `Overlay.data` is the
  merged table; `Overlay.settings` records the winning value, its file, and every
  value it overrode.
- `Overlay.resolve_paths()` resolves the relative paths of the keys you name
  against the file that declared them.

Errors (unreadable file, invalid TOML, wrong shape, missing path) raise
`HierarchyError` with the path in the message. Two of them have their own type,
so a caller can branch on them without reading the message:
`UnresolvedVariableError` carries the name of the variable and the file, and
`UnsupportedFormatError` carries the extension and the file. Both are
`HierarchyError` subclasses. Policy — which sections exist, what their keys
mean, whether duplicates are fatal — stays in the caller.

## Doctor CLI

```bash
uv run config-hierarchy doctor --name myapp
uv run config-hierarchy doctor --name myapp --json
```

`doctor` (alias `check`) prints the files the application finds, the settings each
file contributes, the overrides, and any parse or read problems. It exits `1` when a
found file cannot be read or parsed. Useful options:

- `--cwd`, `--home`, `--system-root` override the scopes.
- `--project-file NAME` adds a project file to the default one; it can be repeated.
- `--entry NAME` and `--dropins NAME` change the config file and fragment directory.
- `--no-parents` limits project discovery to the working directory.
- `--json` emits the same report for tooling.

The command uses Cyclopts for argument parsing and help; it is a thin report over the
same discovery and overlay logic the library uses.

## Rust usage

```rust
use config_hierarchy::{Hierarchy, load};

let hierarchy = Hierarchy::for_app("myapp");
let paths = hierarchy.discover()?;
let merged = load(&paths)?;

let groups = merged.tables("groups")?;      // groups.tables, groups.duplicates
let skillset = merged.single("skillset")?;  // skillset.selected, skillset.overridden
let overlay = merged.overlay();             // overlay.table, overlay.settings
```

`Hierarchy::for_app_in("myapp", "/opt")` changes the machine-wide root.
`Hierarchy::new([".config/myapp", ".myapp"], [".config/myapp"])` builds a custom
layout with several project directories; the first directory of a scope is the write
target. It defaults to current-directory-only discovery; add
`.with_parent_search(true)` for the mise behavior, and `.without_system_dir()` to
drop the machine-wide scope.

The Rust crate is `config-hierarchy-rs` in the same repository. It exposes the same
discovery, expansion and merge model with `PathBuf` paths and `toml::Table` data. It
is not on crates.io yet, so it is consumed as a git dependency; the PyPI package is
the published surface for now.

## Development

```bash
mise dev           # install dependencies and build the native extension
mise test          # pytest + cargo test (100% Python coverage)
mise test-rust-cov # Rust core line coverage (100%)
mise lint          # ruff + clippy
mise format        # pyreorder + ruff + isort + rustfmt
mise docs          # build the documentation site
```

## License

MIT — see [LICENSE](LICENSE) for details.

---

Generated from [copier-uv-plus](https://codeberg.org/jr2804/copier-uv-plus).
