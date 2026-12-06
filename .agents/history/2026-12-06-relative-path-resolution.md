# 04 — Relative paths resolved against the declaring file (#3)

**Status:** shipped in `357f200` — relative paths resolve against the declaring file. The plan is kept for the rationale; the user documentation lives in the README and `docs/configuration.md`.
**Issue:** <https://github.com/jr2804/config-hierarchy/issues/3>
**Phase:** 4 of 8 · **Size:** medium · **Risk:** low

## Goal

A relative path in a config file must resolve against the directory of the
file that declared it, not against the working directory.

```toml
[cache]
dir = ".parsecraft-cache"
```

Today `.parsecraft-cache` is relative to the current working directory, so
the same file means two different things depending on where the command runs,
and a project file and a user file that both declare a relative path resolve
to two different places.

## Design

An **opt-in** step over the overlay, driven by the caller, because only the
caller knows which keys are paths.

```python
overlay = merged.overlay()
resolved = overlay.resolve_paths({"cache.dir", "cache.log"})
# {"cache.dir": Path("/home/u/.config/app/.parsecraft-cache"), ...}
```

Requirements from the issue, all of them:

- an absolute value is returned unchanged;
- a key whose winning value did not come from a file is left alone;
- the resolved value keeps the provenance of the file that declared it;
- the caller supplies the key set.

### Where it lives

The Rust core. The overlay already carries the dotted key, the winning value
and the declaring file for every key, so the resolution is a pure function of
the overlay.

Rust:

```rust
pub struct ResolvedPath {
    pub key: String,
    pub value: PathBuf,
    pub path: PathBuf,   // the file that declared the value
}

impl Overlay<toml::Table, toml::Value> {
    pub fn resolve_paths(&self, keys: &BTreeSet<String>) -> Vec<ResolvedPath>;
}
```

Python:

```python
class Overlay:
    def resolve_paths(self, keys: Iterable[str]) -> dict[str, Path]: ...
```

The Python method returns a mapping; the values that could not be resolved
(non-string value, or no file provenance) are **absent** from the mapping
rather than present with a sentinel. A separate method returns the full
report when the caller wants to know why a key was skipped:

```python
overlay.resolve_path_report({"cache.dir"})
# [ResolvedPath(key=..., value=..., path=..., resolved=True)]
```

### Rules

- Only string values are candidates. A number or a table under a path key is
  skipped.
- The declaring file's **parent directory** is the base. `Path("<env>")` and
  other non-file origins have no directory, so the key is skipped (this
  matters once phase 07 introduces non-file layers).
- The value is joined and then normalised (`..` segments removed) — but not
  resolved against the file system, because the file may not exist on this
  machine.
- `~` is **not** expanded: it is not a relative path, and expanding it would
  make the result depend on the environment. A `~/...` value is returned
  unchanged and documented as "not a relative path".
- The overlay itself is not modified. The resolution is a separate result, so
  `overlay.data` still holds the raw value.

### Files

- `crates/config-hierarchy-rs/src/loading.rs` — `ResolvedPath`,
  `Overlay::resolve_paths()`, the rules.
- `crates/config-hierarchy-py/src/lib.rs` — the binding.
- `src/config_hierarchy/loading.py` — `Overlay.resolve_paths()`,
  `Overlay.resolve_path_report()`.
- `src/config_hierarchy/_native.pyi` — the stub.
- `docs/configuration.md`, `README.md`.

### Tests

- A relative value in a project file resolves against that file's directory.
- The same key in a user file resolves against the user file's directory.
- An absolute value is returned unchanged.
- A key that holds a number is skipped.
- A key that is not in the caller's set is not resolved.
- A relative value with `..` segments is normalised.
- A `~/...` value is returned unchanged.
- A key with no file provenance is skipped (covered once phase 07 lands; until
  then the overlay never produces one).
- The provenance in the report is the declaring file.

### Risks

- **Windows.** `Path::join` with a rooted path (`\foo` or `C:\foo`) replaces
  the base — the same rule as the absolute `user_dir` contract in phase 03.
  A rooted-but-not-absolute Windows path is therefore not joined; it is
  returned unchanged and reported as not resolved.
- **The key set is the caller's.** A missed key stays relative. That is the
  documented trade-off of an opt-in step.

### Dependencies

None.
