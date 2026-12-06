# 03 — `XDG_CONFIG_HOME` for the user scope (#5)

**Status:** shipped in `21d24f0` — the user scope honours `XDG_CONFIG_HOME`. The plan is kept for the rationale; the user documentation lives in the README and `docs/configuration.md`.
**Issue:** <https://github.com/jr2804/config-hierarchy/issues/5>
**Phase:** 3 of 8 · **Size:** medium · **Risk:** low
**Depends on:** phase 01 (the user scope becomes a list of directories)

## Goal

`Hierarchy.for_app("app")` must find the user scope where an XDG-aware
application puts it: `$XDG_CONFIG_HOME/app/` when the variable is set, and
`~/.config/app/` otherwise.

The reporter's reproduction shows the XDG file is never found today.

## Design

`XDG_CONFIG_HOME` is an **absolute** path, while the current user directory
(`.config/<name>`) is **relative to the home directory**. Rust's
`Path::join` replaces the base when the argument is absolute, and Python's
`Path.join` does the same — so an absolute user directory already means "this
path, not under the home directory". That behaviour is currently undocumented
and accidental; this phase makes it an explicit contract.

### Rust core

```rust
/// The XDG config home, when the environment sets an absolute path.
fn xdg_config_home() -> Option<PathBuf>;

/// The default layout for `name`, honouring `XDG_CONFIG_HOME`.
pub fn for_app(name: &str) -> Self;

/// The same layout with an explicit XDG root — the testable seam.
pub fn for_app_with_xdg(name: &str, xdg: Option<PathBuf>) -> Self;
```

`for_app_with_xdg(name, None)` is today's behaviour; `for_app_with_xdg(name,
Some(root))` puts the user scope at `root/<name>`.

`for_app()` reads the environment and calls `for_app_with_xdg()`.
**`for_app_with_xdg()` is the tested entry point** — the crate is edition 2024
with `unsafe_code = "forbid"`, so `std::env::set_var` cannot be used in the
tests and the environment read must be injectable.

An empty `XDG_CONFIG_HOME` is ignored (the XDG specification says an empty
value means "unset"). A relative value is ignored as well, because joining a
relative path onto the home directory would defeat the purpose.

### Python

`Hierarchy.for_app()` reads `os.environ` itself:

```python
@classmethod
def for_app(
    cls,
    name: str,
    *,
    system_root: Path | None = Path("/etc"),
    project_files: tuple[str, ...] | None = None,
    search_parents: bool = True,
    xdg_config_home: Path | None = None,   # None = read the environment
) -> Hierarchy:
```

`xdg_config_home=None` reads `XDG_CONFIG_HOME`; passing a path forces it, and
`xdg_config_home=False`... no — the explicit "off" value is a separate
sentinel. Cleaner: the keyword takes `Path | None`, where `None` means "read
the environment", and a separate boolean `use_xdg: bool = True` turns the
environment off. Both keywords are new and optional.

The Python and Rust constructors must agree. The shared contract is tested on
both sides with the same fixture.

### The absolute `user_dir` contract

Document it explicitly:

> A `user_dir` (or `user_dirs` entry) that is absolute is used as it is; the
> home directory is not prepended. A relative one is resolved against the home
> directory.

That sentence goes into the README, `docs/configuration.md` and the Rust
doc comment of the field.

### The doctor CLI

`cli.py` calls `Hierarchy.for_app()`, so it inherits the XDG behaviour. It
must also report the resolved user directory in the JSON report, so a user can
see *which* directory was searched. The report currently shows `system_dir`;
add `user_dir`.

### Files

- `crates/config-hierarchy-rs/src/discovery.rs` — `xdg_config_home()`,
  `for_app_with_xdg()`, the doc comment on the field.
- `src/config_hierarchy/discovery.py` — the `for_app()` keywords.
- `src/config_hierarchy/cli.py` — the `user_dir` in the report.
- `tests/test_hierarchy_discovery.py` — the Python side (`monkeypatch`).
- `crates/config-hierarchy-rs/src/discovery.rs` tests — the Rust side through
  `for_app_with_xdg()`.
- `README.md`, `docs/configuration.md`.

### Tests

- With `XDG_CONFIG_HOME` set to an absolute path, `for_app()` finds the file
  under `<xdg>/<name>/config.toml`.
- Without it, the file under `~/.config/<name>/config.toml` is found.
- An empty `XDG_CONFIG_HOME` is ignored.
- A relative `XDG_CONFIG_HOME` is ignored.
- The doctor report shows the resolved user directory.
- Rust and Python agree on the same fixture (same expected path).

### Risks

- **A behaviour change for XDG users.** An application that today reads
  `~/.config/app/` and has a stray `XDG_CONFIG_HOME` in its environment would
  suddenly read the other directory. This is the point of the issue, but it
  belongs in the release notes.
- **Windows.** `XDG_CONFIG_HOME` is a Unix convention. The variable is
  honoured on every platform (some Windows tools set it), but the fallback
  stays `~/.config`.

### Dependencies

None. The one new dependency is the environment read, which is in the
standard library on both sides.
