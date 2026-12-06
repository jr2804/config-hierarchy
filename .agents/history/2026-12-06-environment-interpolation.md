# 05 — `${VAR}` interpolation (#9)

**Status:** shipped in `d463278` — the `${VAR}` placeholders are interpolated. The plan is kept for the rationale; the user documentation lives in the README and `docs/configuration.md`.
**Issue:** <https://github.com/jr2804/config-hierarchy/issues/9>
**Phase:** 5 of 8 · **Size:** medium · **Risk:** low

## Goal

A committed config file must be able to reference a machine-specific value:

```toml
[credentials]
password = "${MY_SECRET}"
```

Today the placeholder reaches the application unchanged.

## Design

A **post-parse** step over the loaded tables, so a `${...}` sequence in a
non-string value is left alone.

### Syntax

- `${VAR}` — the value of `VAR`.
- `${VAR:-default}` — the value of `VAR` when it is set, otherwise `default`.
- `$${VAR}` — an escaped placeholder, left as `${VAR}`.

### Strictness

The issue asks for a decision. **Recommendation: strict by default, with an
opt-out.**

- Strict: an unset variable without a default raises a `HierarchyError` that
  names the variable and the file that used it. A secret that is missing is a
  configuration error, and the ecosystem's silent behaviour hides exactly the
  case where it hurts.
- Lenient (`strict=False`): the placeholder is left in place, unchanged.

`${VAR:-default}` never raises.

This is a decision for `.agents/HISTORY.md`: the library fails loudly on an
unresolved placeholder unless the caller asks otherwise.

### Where

The interpolation runs on the parsed tables, **before** the overlay, so
`Overlay.settings` reports the interpolated value. Interpolating afterwards
would make the provenance report misleading — the issue names that trap.

Rust core:

```rust
pub trait Resolver {
    fn resolve(&self, name: &str) -> Option<String>;
}

/// Interpolate every string value of every file, in place.
pub fn interpolate_with<F>(files: &mut [ConfigFile<toml::Table>], resolve: F, strict: bool)
    -> Result<(), Error>;

/// Interpolate with the process environment.
pub fn interpolate(files: &mut [ConfigFile<toml::Table>], strict: bool) -> Result<(), Error>;
```

The `Resolver` closure lets the caller decide what "unset" means and where the
values come from — the environment, a secrets manager, a test fixture.

Python:

```python
merged = load(paths, interpolate=True)            # os.environ
merged = load(paths, interpolate=True, env=my_env) # an explicit mapping
merged = load(paths, interpolate=True, strict=False)
```

`load()` keeps its current signature and adds keyword-only options:

```python
def load(
    paths: Sequence[Path],
    *,
    interpolate: bool = False,
    env: Mapping[str, str] | None = None,
    strict: bool = True,
) -> MergedConfig:
```

**`interpolate` defaults to `False`**: the library must not change a value
without being asked. The README and the docstring state that values are
returned verbatim by default, which is the note the issue asks for in the
"out of scope" case.

### One implementation, not two

The interpolation happens in the Rust core over `toml::Value`, so the PyO3
binding gets it for free. The native `load()` grows the options and converts
the interpolated table to Python objects:

```text
#[pyfunction]
fn load(py, paths, interpolate: bool, env: Option<HashMap<String, String>>, strict: bool)
```

The Python side passes `os.environ` when `env is None` and `interpolate` is
true. The environment is read once, in Python, and handed to Rust as a map —
the Rust core never reads the environment on its own except through
`interpolate()`, which is the Rust-native convenience.

### Rules

- Only `toml::Value::String` is interpolated. Numbers, booleans, datetimes
  and arrays of non-strings are untouched.
- Arrays of strings are interpolated element by element.
- Nested tables are walked recursively.
- A placeholder inside a longer string is replaced in place
  (`"prefix ${VAR} suffix"`).
- `$${VAR}` produces a literal `${VAR}`.

### Files

- `crates/config-hierarchy-rs/src/loading.rs` — the interpolation, the
  `Resolver`, the new error variant.
- `crates/config-hierarchy-rs/src/error.rs` — `Error::UnresolvedVariable`
  (variable name + file path).
- `crates/config-hierarchy-py/src/lib.rs` — the `load()` options.
- `src/config_hierarchy/loading.py` — the `load()` keywords.
- `src/config_hierarchy/_native.pyi` — the stub.
- `README.md`, `docs/configuration.md` — the syntax and the strictness rule.

### Tests

- `${VAR}` is replaced with the value.
- `${VAR:-default}` falls back to the default when the variable is unset.
- An unset variable without a default raises in strict mode and is left alone
  in lenient mode.
- The error names the variable and the file.
- A number or a boolean that contains `${...}` is untouched.
- A nested table and an array of strings are interpolated.
- `$${VAR}` yields the literal `${VAR}`.
- A placeholder in the middle of a string is replaced in place.
- The overlay reports the interpolated value, not the raw one.
- `interpolate=False` (the default) returns the values verbatim.

### Risks

- **A value that legitimately contains `${...}`** — a shell snippet, a regex,
  a template for another tool — is interpolated when the caller asks for it.
  The default is off, so nothing changes unless requested.
- **Secrets in the provenance report.** After interpolation, `Overlay.settings`
  holds the secret value. That is the price of interpolation, and the caller
  asked for it.

### Dependencies

None.
