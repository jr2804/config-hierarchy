//! Discover, merge and overlay a layered TOML configuration hierarchy.
//!
//! The layout is the one mise uses: project files first, then a project
//! `config.toml` with `conf.d` drop-ins, then the same under the home
//! directory, then the machine-wide directory. [`Hierarchy::for_app`] searches
//! project directories from the working directory up to the filesystem root.
//! Hidden (`.name.toml`) and `name.local.toml` variants outrank the shared file
//! they belong to.
//!
//! The crate only knows files, tables and values. Section names and the policy
//! for duplicate tables stay in the caller.

mod discovery;
mod error;
mod loading;

pub use discovery::{Hierarchy, Location, Scope, expand};
pub use error::Error;
pub use indexmap::IndexMap;
pub use loading::{
    ConfigFile, Duplicate, MergedConfig, Overlay, Overridden, ResolvedPath, Setting, Single,
    SingleEntry, TableAccess, TableEntry, Tables, TomlAccess, interpolate, interpolate_with, load,
    resolve_paths_with,
};
