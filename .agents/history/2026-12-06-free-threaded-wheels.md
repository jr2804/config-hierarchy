# 08 — Free-threaded wheels (#1)

**Status:** shipped in `d37a6dd` — the free-threaded wheel ships for 3.14t. The plan is kept for the rationale; the user documentation lives in the README and `docs/configuration.md`.
**Issue:** <https://github.com/jr2804/config-hierarchy/issues/1>
**Phase:** 8 of 8 · **Size:** medium · **Risk:** medium (CI and release cost)

## Goal

A free-threaded CPython (3.13t, 3.14t, 3.15t) must be able to install
`config-hierarchy` from a wheel. Today the only published wheels are
`cp313-abi3`, which a free-threaded interpreter rejects — and force-copying
the GIL wheel into a free-threaded environment fails with
`SystemError: init function of _native returned uninitialized object`.

## The constraint that decides the design

From the PyO3 guide (PyO3 0.30, the version this crate uses):

> The free-threaded build uses a completely new ABI and there is not yet an
> equivalent to the limited API for the free-threaded ABI. That means if your
> crate depends on PyO3 using the `abi3` feature or an `abi3-pyxx` feature,
> PyO3 will print a warning and ignore that setting when building extension
> modules using the free-threaded interpreter. […] you will need to update
> your release procedure to also upload a **version-specific** free-threaded
> wheel.

So the `abi3t` route the issue suggests **is not available yet**. The
free-threaded wheel has to be version-specific: `cp313t`, `cp314t`, `cp315t`.
That is a different artefact from the `cp313-abi3` wheel and it multiplies the
release matrix.

Two more facts from the same guide:

- PyO3 supports the free-threaded build since 0.23, so 0.30.1 is fine.
- Since PyO3 0.28, a module is assumed thread-safe unless it opts out with
  `#[pymodule(gil_used = true)]`. This crate does not opt out, so the module
  is already free-threaded ready — no change needed in
  `crates/config-hierarchy-py/src/lib.rs`.

## Design

### The build

Two builds of the same crate:

- the GIL build keeps `abi3-py313` and produces the existing
  `cp313-abi3` wheel;
- the free-threaded build is pointed at a free-threaded interpreter. PyO3
  ignores the `abi3` feature there and warns, which is expected.

maturin emits the `cp3XXt` tag when it builds against a free-threaded
interpreter, so the release matrix needs a second wheel per platform.

### The matrix

The issue's example (`cp314-cp314t` and `cp315-abi3.abi3t`) shows two shapes.
Only the version-specific one is reachable today, so the matrix grows by the
number of free-threaded versions that are supported.

**Recommendation: one free-threaded minor version — the newest stable one.**

| Platform | GIL wheel | Free-threaded wheel |
| -------- | --------- | -------------------- |
| linux-x86_64 | `cp313-abi3` | `cp314t` |
| linux-aarch64 | `cp313-abi3` | `cp314t` |
| macos-x86_64 | `cp313-abi3` | `cp314t` |
| macos-arm64 | `cp313-abi3` | `cp314t` |
| windows-x86_64 | `cp313-abi3` | `cp314t` |

Five extra wheels per release. Supporting 3.13t as well would mean ten, and
3.15t fifteen; the older free-threaded versions can still build from source,
which is what the issue's reporter does today.

This changes AGENTS.md rule 9, which pins the wheel matrix — the rule itself
requires the matrix and the rule to change together.

### The CI

- A CI cell installs a free-threaded interpreter and proves the wheel
  installs and imports: `uv venv --python 3.14t` plus
  `uv pip install --only-binary=:all: dist/*.whl` plus
  `python -c "import config_hierarchy"`. The `--only-binary=:all:` flag is
  what proves a wheel exists; without it the build would fall back to the
  source.
- The existing matrix stays as it is (3.13, 3.14, 3.15-dev × 3 operating
  systems).

### The release

- The wheels job gets a free-threaded variant per platform, built with
  maturin against the free-threaded interpreter.
- The sdist is unchanged.
- The publish step is unchanged.

### Files

- `.github/workflows/release.yml` — the wheel matrix.
- `.github/workflows/ci.yml` — the free-threaded install cell.
- `crates/config-hierarchy-py/Cargo.toml` — nothing; the `abi3-py313`
  feature is ignored for the free-threaded build.
- `AGENTS.md` — rule 9.
- `README.md` — the wheel list.
- `pyproject.toml` — the classifiers can name the free-threaded support.

### Tests

There is no unit test for this; the proof is the CI cell and the published
wheels.

- The CI cell installs the built wheel into a free-threaded interpreter with
  `--only-binary=:all:` and imports the package.
- The doctor CLI runs in the free-threaded environment.
- The wheel tags are checked after the build: the tag of every wheel in
  `dist/` is inspected, and a free-threaded wheel is required to exist.

### Risks

- **CI cost.** One more matrix entry per operating system.
- **The `abi3` warning during the free-threaded build.** Expected and
  harmless, but it is noise in the build log.
- **Only the newest free-threaded version is covered.** A consumer on 3.13t
  still needs a Rust toolchain. That is a deliberate trade-off, and it is the
  cheapest version of the fix.
- **The `abi3t` route.** When PyO3 and maturin support the free-threaded
  limited API, one wheel per platform would cover every free-threaded
  version. Revisit then; the matrix would shrink to one extra wheel per
  platform again.
