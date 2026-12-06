# config-hierarchy-rs

Discover, merge and overlay a layered TOML configuration hierarchy.

This is the Rust core behind the Python [`config-hierarchy`](https://pypi.org/project/config-hierarchy/)
package. It follows the same layout as mise: a machine-wide config, a per-user
config, and project files from the filesystem root down to the working directory.
Local variants (`.name.local.toml`, `name.local.toml`, `.name.toml`) outrank the
shared file they belong to.

```rust
use config_hierarchy::{Hierarchy, load};

let hierarchy = Hierarchy::for_app("myapp");
let paths = hierarchy.discover()?;
let merged = load(&paths)?;

let groups = merged.tables("groups")?;
let skillset = merged.single("skillset")?;
let overlay = merged.overlay();
# Ok::<(), config_hierarchy::Error>(())
```

`Hierarchy::for_app_in("myapp", "/opt")` changes the machine-wide root.
`Hierarchy::new([".config/myapp", ".myapp"], [".config/myapp"])` builds a custom
layout with several project directories; the first directory of a scope is the write
target. Add `.with_parent_search(true)` to walk up to the filesystem root.

The core only knows files and tables. Section names such as `groups` or `skillset`
and the policy for duplicates stay in the caller.
