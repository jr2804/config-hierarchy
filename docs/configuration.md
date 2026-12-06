---
title: Configuration
---

## Configuration

`config-hierarchy` follows the same discovery model as mise: a machine-wide layer,
a per-user layer, and project layers from the filesystem root down to the working
directory. Later layers are closer, and a closer definition wins.

### Scopes

`Hierarchy.for_app("myapp")` uses:

| Scope   | Directory                         | Files                                             |
| ------- | --------------------------------- | ------------------------------------------------- |
| Project | working directory and its parents | `myapp.toml`, `.myapp.toml`, local variants       |
| Project | `.config/myapp/`                  | `config.toml`, local variants, `conf.d/*.toml`    |
| User    | `~/.config/myapp/`                | `config.toml`, local variants, `conf.d/*.toml`    |
| System  | `/etc/myapp/`                     | `config.toml`, local variants, `conf.d/*.toml`    |

The project scope is checked first, starting at the working directory and walking
up to the filesystem root. The user scope follows, then the system scope. Discovery
returns existing files in that order, so the first file is the highest precedence.

`system_root` changes the machine-wide root; `Hierarchy.for_app("myapp",
system_root=Path("/opt"))` reads `/opt/myapp`.

### Precedence

Within one directory:

1. `.name.local.toml`
2. `name.local.toml`
3. `.name.toml`
4. `name.toml`

`conf.d` fragments load below the directory entry. Fragments are sorted by name,
so the alphabetically last fragment wins. A local fragment stays in its fragment's
slot above the shared file it belongs to, for example:

```text
conf.d/.20-b.local.toml
conf.d/20-b.local.toml
conf.d/.20-b.toml
conf.d/20-b.toml
conf.d/10-a.toml
```

The same rule applies to `config.toml` and to project files such as `myapp.toml`.
In merge order (lowest to highest), that is system, then user, then project
directories from the root down to the working directory, with local variants before
shared files and `conf.d` fragments before the directory entry.

### Local files

Local and hidden files are for values that belong to one machine or one developer:

- `myapp.local.toml` — a visible local override
- `.myapp.toml` — a hidden project override
- `.myapp.local.toml` — a hidden local override

They are read automatically, so they must not be committed. Add the variants your
application uses to `.gitignore`:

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

Do not ignore the shared files (`myapp.toml`, `config.toml`, or shared `conf.d`
fragments); those are the defaults the project commits.

### Python

```python
from config_hierarchy import Hierarchy, load

hierarchy = Hierarchy.for_app("myapp")
paths = hierarchy.discover()          # existing files, closest first
merged = load(paths)

overlay = merged.overlay()
print(overlay.data["tools"]["node"])
for setting in overlay.settings:
    print(setting.key, setting.value, setting.path)
    for old in setting.overridden:
        print("  was", old.value, "from", old.path)
```

`tables()` and `single()` keep the original table-level model:

- `tables("groups")` keeps the first definition of every table and reports later
  duplicates with both origins.
- `single("skillset")` returns the closest definition and every overridden one.

`locations()` returns every candidate even when it does not exist, with `scope`
(`project`, `user`, `system`), `local`, and `dropin` flags. The doctor command uses
it to explain what was searched.

### Doctor

```bash
uv run config-hierarchy doctor --name myapp
uv run config-hierarchy doctor --name myapp --no-parents
uv run config-hierarchy doctor --name myapp --json
```

`doctor` (alias `check`) lists the files that exist, the settings they set, the
values they override, and any read or parse errors. It exits `1` if a found file
cannot be loaded. `--no-parents` restricts project discovery to the working
directory; the other options (`--cwd`, `--home`, `--system-root`, `--project-file`,
`--entry`, `--dropins`) match the library fields.

### Rust

```rust
use config_hierarchy::{Hierarchy, load};

let hierarchy = Hierarchy::for_app("myapp");
let merged = load(&hierarchy.discover()?)?;
let overlay = merged.overlay();

println!("{:?}", overlay.table.get("tools"));
for setting in &overlay.settings {
    println!("{} = {:?} ({})", setting.key, setting.value, setting.path.display());
}
```

`Hierarchy::new(project_dir, user_dir)` builds a custom layout without parent
search; add `.with_parent_search(true)` to walk up to the filesystem root.
`Hierarchy::for_app_in("myapp", "/opt")` changes the machine-wide root.
