---
title: Contributing
---

## Contributing

Contributions are welcome! Here's how you can help.

### Development Setup

```bash
# Clone the repository
git clone https://github.com/jr2804/config-hierarchy.git
cd config-hierarchy

# Install the pinned tool versions (ruff, ty, rumdl, pyreorder, rust, ...).
# Then sync the dev dependencies declared in pyproject.toml and add the Rust
# components the tasks need (clippy, rustfmt, llvm-tools-preview); mise
# installs Rust with a minimal profile. (`mise install` only installs the
# tools; `mise dev` is the task that syncs the Python dev deps and prepares
# the Rust toolchain.)
mise install
mise dev
```

### Running Tests

```bash
mise test           # pytest + cargo test, 100% Python coverage
mise test-rust-cov  # Rust core line coverage (100%)
```

### Code Quality

```bash
# The single command a contributor should run before opening a PR:
mise all           # runs test, lint, spell, format, format-md, docs

# Individual steps (use these while iterating):
mise build         # build and install the native extension (maturin develop)
mise lint          # ruff check --fix + cargo clippy
mise spell         # codespell
mise typecheck     # static type check (ty)
mise format        # ruff format + import sorting + pyreorder + cargo fmt
mise format-md     # rumdl over Markdown
mise bump          # uv-bump, then uv sync -U --dev --all-extras --all-groups
mise docs          # build the Zensical documentation
```

### Pull Requests

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request
