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
| Project | working directory and its parents | `myapp.toml` (local variants), `.config/myapp.toml` |
| Project | `.config/myapp/`                  | `config.toml`, local variants, `conf.d/*.toml`    |
| User    | `~/.config/myapp/`                | `config.toml`, local variants, `conf.d/*.toml`    |
| System  | `/etc/myapp/`                     | `config.toml`, local variants, `conf.d/*.toml`    |

The project scope is checked first, starting at the working directory and walking
up to the filesystem root. The user scope follows, then the system scope. Discovery
returns existing files in that order, so the first file is the highest precedence.

`.config/<name>.toml` holds a whole project configuration as one file. It ranks
below the root `<name>.toml` and above `.config/<name>/config.toml`, the same
position mise gives `.config/mise.toml`.

`system_root` changes the machine-wide root; `Hierarchy.for_app("myapp",
system_root=Path("/opt"))` reads `/opt/myapp`.

The user scope honours `XDG_CONFIG_HOME`: when it names an absolute path, the user
config lives in `<XDG_CONFIG_HOME>/<name>/` instead of `~/.config/<name>/`. An empty
or relative value is ignored. `xdg_config_home` forces that path and
`use_xdg=False` ignores the variable:

```python
hierarchy = Hierarchy.for_app("myapp", xdg_config_home=Path("/etc/xdg"))
```

A user directory that is absolute is used as it is — the home directory is not
prepended to it. The Rust core spells the same with
`Hierarchy::for_app_with_xdg("myapp", None)`.

`system_root=None` drops the machine-wide scope, and `search_parents=False` limits
project discovery to the working directory:

```python
hierarchy = Hierarchy.for_app(
    "myapp",
    search_parents=False,
    system_root=None,
)
```

The Rust core spells that project-and-user-only layout with
`.with_parent_search(false)` and `.without_system_dir()`.

`for_app()` configures one directory per scope. A custom `Hierarchy` accepts several
directories per scope; they are searched in the order given, after the named project
files for each ancestor:

```python
hierarchy = Hierarchy(
    project_dirs=(Path(".config/myapp"), Path(".myapp")),
    user_dirs=(Path(".config/myapp"),),
    system_dirs=(Path("/etc/myapp"),),
    project_files=("myapp.toml",),
    search_parents=True,
)
```

`writable_location()` targets the first directory of the scope. The breaking
migration from earlier releases is mechanical: `project_dir=x` becomes
`project_dirs=(x,)`, and the same for `user_dir` and `system_dir` (`None` becomes
`()`).

### Precedence

Within one directory:

1. `.name.local.toml`
2. `name.local.toml`
3. `.name.toml`
4. `name.toml`

The rule is per file: every configured file keeps its own group, so the shared file
of the first configured file ranks above the local variants of the second one.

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
directories from the root down to the working directory, with the local variants of
a file before its shared file and `conf.d` fragments before the directory entry.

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

`load(paths)` reads the files in the order it was given: the first file has the
highest precedence, so a key that several files set keeps the value of the first one
and every later definition is reported as overridden.

Only TOML is supported. A file whose extension is not `toml` is rejected before it
is read, so a YAML file reports the format instead of a TOML parse error:

```text
/path/c.yaml: unsupported config format '.yaml'; only TOML is supported
```

The errors a caller has to branch on have their own type, so the details are
readable without parsing the message:

| Error                     | Carries                    |
| ------------------------ | -------------------------- |
| `UnresolvedVariableError` | the variable and the file  |
| `UnsupportedFormatError`  | the extension and the file |

Both are `HierarchyError` subclasses, so `except HierarchyError` still catches
everything the library raises.

### Environment variables

A string value may reference an environment variable:

```toml
[credentials]
password = "${MY_SECRET}"
```

```python
merged = load(paths, interpolate=True)
```

`${VAR}` is replaced by the value of `VAR`, `${VAR:-default}` falls back to
`default` when the variable is unset or empty, and `$${VAR}` is the literal
`${VAR}`. Only string values are interpolated, and the interpolation happens
before the merge, so the provenance report shows the interpolated value. With
`strict`, which is the default once the interpolation is on, a variable that is
unset and has no default is an error that names the variable and the file;
`strict=False` leaves the placeholder in place. Without `interpolate=True` the
values are returned verbatim.

The interpolation happens after parsing, so the placeholder has to be a quoted
string — `${PORT}` on its own is not valid TOML and the file fails to parse
before the interpolation runs:

```toml
timeout = "${PORT}"   # the string "8080"
```

The result is therefore always a string. A number, a boolean and a datetime in
the file are never touched, and a value that was a number does not stay one: a
schema that wants an integer has to coerce the string itself.

### Layers that are not files

The environment and the command line are configuration sources too. A layer that
does not come from a file is built with `env_layer()` or `cli_layer()` and merged
like any other layer:

```python
from config_hierarchy import MergedConfig, env_layer

layer = env_layer("APP_", delimiter="__")
merged = MergedConfig(files=(*layer, *merged.files))
```

`APP_ROUTING__PREFERENCE=quality` becomes `{"routing": {"preference": "quality"}}`:
the prefix is stripped, the delimiter splits the nesting and every segment is
lower-cased. `aliases` moves a leaf to another dotted path.

The layer carries the reserved origin path `<env:APP_>`, and a command-line
layer carries `<cli:NAME>`, so the provenance report says where the values came
from instead of every consumer inventing a sentinel. The doctor command takes
`--env-prefix` and lists the layer it found.

### Writing

The library is read-only, but it names the file a write belongs in, so a consumer
never has to guess the path:

```python
hierarchy = Hierarchy.for_app("myapp")
target = hierarchy.writable_location("user")   # ~/.config/myapp/config.toml
```

The target is the shared entry file of the scope — never a local variant and never a
drop-in fragment — and it comes from the same ranking the reader uses. It is `None`
when the scope is not part of the layout. The doctor report lists the target of every
scope.

### Relative paths

A relative path in a config file is resolved against the directory of the file
that declared it, not against the working directory:

```python
overlay = merged.overlay()
resolved = overlay.resolve_paths({"cache.dir"})
```

Only the keys the caller names are resolved, because only the caller knows which
of them are paths. An absolute value is returned unchanged, a value that is not a
string is left out of the result, and `resolve_path_report()` returns the
provenance of every key it looked at.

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
directory; `--project-file` adds a file to the default project files and can be
repeated; the other options (`--cwd`, `--home`, `--system-root`, `--entry`,
`--dropins`) match the library fields.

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

`Hierarchy::new([".config/myapp", ".myapp"], [".config/myapp"])` builds a custom
layout with several project directories; the first directory of a scope is the write
target. It defaults to current-directory-only discovery; add
`.with_parent_search(true)` to walk up to the filesystem root.
`Hierarchy::for_app_in("myapp", "/opt")` changes the machine-wide root, and
`.without_system_dir()` drops that scope.

A scope may hold several directories. Discovery checks the named project files
first, then every project directory in the order given, for each ancestor; user and
system directories follow their own order. `writable_location` writes to the first
directory of the scope.
