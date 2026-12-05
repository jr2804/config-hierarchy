# Config Hierarchy

> Discover, merge and overlay a layered TOML configuration hierarchy.

<!-- markdownlint-disable MD033 -->
<p align="center">
  <a href="#"><img alt="Python 3.14+" src="https://img.shields.io/badge/python-3.14%2B-3776ab?logo=python"></a>
  <a href="LICENSE"><img alt="License" src="https://img.shields.io/badge/license-MIT-green.svg"></a>
  <a href="https://github.com/jr2804/config-hierarchy/actions"><img alt="CI" src="https://github.com/jr2804/config-hierarchy/actions/workflows/ci.yml/badge.svg"></a>
</p>
<!-- markdownlint-enable MD033 -->

This is the pattern mise, Cargo and many developer tools use: project files first,
then a project `config.toml` with `conf.d` drop-ins, then the same under the home
directory. The library finds the files, parses them, and merges their tables while
keeping the origin of every definition.

## Install

```bash
uv add config-hierarchy
# or
pip install config-hierarchy
```

## Usage

```python
from pathlib import Path

from config_hierarchy import Hierarchy, load

hierarchy = Hierarchy(
    project_dir=Path(".config") / "myapp",
    home_dir=Path(".config") / "myapp",
    project_files=("myapp.local.toml",),
)

paths = hierarchy.discover(cwd=Path.cwd(), home=Path.home())  # closest first
merged = load(paths)

groups, duplicates = merged.tables("groups")      # first definition kept
skillset, overridden = merged.single("skillset")  # closest definition wins
```

- `Hierarchy.discover()` returns the files that exist, in precedence order.
- `Hierarchy.expand()` expands explicit files or directories (`config.toml`,
  sibling `*.toml`, then `conf.d/*.toml`).
- `MergedConfig.tables()` merges named tables and reports duplicates with both
  origins instead of silently overriding them.
- `MergedConfig.single()` returns the highest-precedence table plus every
  overridden definition.

Errors (unreadable file, invalid TOML, wrong shape, missing path) raise
`HierarchyError` with the path in the message. Policy — which sections exist,
what their keys mean, whether duplicates are fatal — stays in the caller.

## Development

```bash
mise dev        # install dependencies
mise test       # pytest with the 100 % coverage gate
mise lint       # ruff + ty + codespell
mise docs-build # build the documentation site
```

## License

MIT — see [LICENSE](LICENSE) for details.

---

Generated from [copier-uv-plus](https://codeberg.org/jr2804/copier-uv-plus).
