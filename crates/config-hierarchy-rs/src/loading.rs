//! Read configuration files and merge their tables, keeping provenance.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use indexmap::IndexMap;

use crate::error::Error;

/// One parsed configuration file.
#[derive(Debug, Clone, PartialEq)]
pub struct ConfigFile<T> {
    /// Path the data came from.
    pub path: PathBuf,
    /// Parsed table.
    pub data: T,
}

/// One named table and the file that defined it.
#[derive(Debug, Clone, PartialEq)]
pub struct TableEntry<V> {
    /// Table name.
    pub name: String,
    /// Table body.
    pub body: V,
    /// File that defined the table.
    pub path: PathBuf,
}

/// A named table defined more than once; the first definition is kept.
#[derive(Debug, Clone, PartialEq)]
pub struct Duplicate<V> {
    /// Table name.
    pub name: String,
    /// Definition that was kept.
    pub kept: TableEntry<V>,
    /// Definition that was dropped.
    pub dropped: TableEntry<V>,
}

/// One definition that lost to a higher-precedence one.
#[derive(Debug, Clone, PartialEq)]
pub struct Overridden<V> {
    /// Value that was dropped.
    pub value: V,
    /// File that defined it.
    pub path: PathBuf,
}

/// One value in the merged configuration and where it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Setting<V> {
    /// Dotted key path, such as `tools.node`.
    pub key: String,
    /// Winning value.
    pub value: V,
    /// File that defined the winning value.
    pub path: PathBuf,
    /// Lower-precedence definitions, in the order they were dropped.
    pub overridden: Vec<Overridden<V>>,
}

/// The deep-merged configuration plus the provenance of every value.
#[derive(Debug, Clone, PartialEq)]
pub struct Overlay<T, V> {
    /// Merged table; the closest file wins for every key.
    pub table: T,
    /// Every value that was set or overridden, in first-appearance order.
    pub settings: Vec<Setting<V>>,
}

/// One path value resolved against the file that declared it.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedPath {
    /// Dotted key path.
    pub key: String,
    /// The resolved path; an absolute value is returned unchanged.
    pub value: PathBuf,
    /// The file that declared the value.
    pub path: Option<PathBuf>,
    /// `true` when the value was relative and joined to the declaring file.
    pub resolved: bool,
}

/// A single table and the file that defined it.
#[derive(Debug, Clone, PartialEq)]
pub struct SingleEntry<V> {
    /// Table body.
    pub body: V,
    /// File that defined the table.
    pub path: PathBuf,
}

/// Every configuration file in precedence order (closest first).
#[derive(Debug, Clone, PartialEq)]
pub struct MergedConfig<T> {
    /// Parsed files, in precedence order.
    pub files: Vec<ConfigFile<T>>,
}

/// Named tables from every file, plus every duplicate that was dropped.
#[derive(Debug)]
pub struct Tables<V> {
    /// First definition of every name, in first-appearance order.
    pub tables: IndexMap<String, TableEntry<V>>,
    /// Later definitions that were dropped.
    pub duplicates: Vec<Duplicate<V>>,
}

/// The closest definition of a single table, plus every overridden one.
#[derive(Debug)]
pub struct Single<V> {
    /// Highest-precedence definition, if any.
    pub selected: Option<SingleEntry<V>>,
    /// Lower-precedence definitions.
    pub overridden: Vec<SingleEntry<V>>,
}

/// Abstraction over a table/value representation.
///
/// The merge algorithm is shared by `toml::Table` (Rust callers) and Python
/// dictionaries (`PyO3` bindings), so `tables`/`single` never have to convert
/// values just to inspect their shape.
pub trait TableAccess {
    /// Table representation.
    type Table: Clone;
    /// Value representation.
    type Value: Clone;

    /// Create an empty table.
    fn empty_table(&self) -> Self::Table;
    /// Look up a key.
    fn get(&self, table: &Self::Table, key: &str) -> Option<Self::Value>;
    /// Treat a value as a table when it is one.
    fn as_table(&self, value: &Self::Value) -> Option<Self::Table>;
    /// Iterate table entries in insertion order.
    fn entries(&self, table: &Self::Table) -> Vec<(String, Self::Value)>;
    /// Insert a key into a table.
    fn insert(&self, table: &mut Self::Table, key: String, value: Self::Value);
    /// Wrap a table as a value.
    fn table_into_value(&self, table: Self::Table) -> Self::Value;
    /// The value as a string, when it is one.
    ///
    /// An access that has no string values leaves the path resolution
    /// without candidates.
    fn as_str(&self, value: &Self::Value) -> Option<String>;
}

/// [`TableAccess`] for [`toml::Table`].
#[derive(Debug, Clone, Copy, Default)]
pub struct TomlAccess;

impl TableAccess for TomlAccess {
    type Table = toml::Table;
    type Value = toml::Value;

    fn empty_table(&self) -> Self::Table {
        toml::Table::new()
    }

    fn get(&self, table: &Self::Table, key: &str) -> Option<Self::Value> {
        table.get(key).cloned()
    }

    fn as_table(&self, value: &Self::Value) -> Option<Self::Table> {
        value.as_table().cloned()
    }

    fn entries(&self, table: &Self::Table) -> Vec<(String, Self::Value)> {
        table
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect()
    }

    fn insert(&self, table: &mut Self::Table, key: String, value: Self::Value) {
        table.insert(key, value);
    }

    fn table_into_value(&self, table: Self::Table) -> Self::Value {
        toml::Value::Table(table)
    }

    fn as_str(&self, value: &Self::Value) -> Option<String> {
        value.as_str().map(ToOwned::to_owned)
    }
}

impl<T> MergedConfig<T> {
    /// Wrap parsed files in a merged configuration.
    #[must_use]
    pub fn new(files: Vec<ConfigFile<T>>) -> Self {
        Self { files }
    }

    /// Named tables from every file; duplicates are reported, never silently
    /// overridden.
    ///
    /// # Errors
    ///
    /// Returns [`Error::SectionNotTable`] or [`Error::EntryNotTable`] when a
    /// value has the wrong shape.
    pub fn tables_with<A>(&self, access: &A, key: &str) -> Result<Tables<A::Value>, Error>
    where
        A: TableAccess<Table = T>,
    {
        let mut merged: IndexMap<String, TableEntry<A::Value>> = IndexMap::new();
        let mut duplicates = Vec::new();
        for config in &self.files {
            let section = match access.get(&config.data, key) {
                Some(value) => access
                    .as_table(&value)
                    .ok_or_else(|| Error::SectionNotTable {
                        path: config.path.clone(),
                        key: key.to_owned(),
                    })?,
                None => access.empty_table(),
            };
            for (name, body) in access.entries(&section) {
                if access.as_table(&body).is_none() {
                    return Err(Error::EntryNotTable {
                        path: config.path.clone(),
                        key: key.to_owned(),
                        name,
                    });
                }
                let entry = TableEntry {
                    name: name.clone(),
                    body,
                    path: config.path.clone(),
                };
                if let Some(kept) = merged.get(&name) {
                    let kept = kept.clone();
                    duplicates.push(Duplicate {
                        name,
                        kept,
                        dropped: entry,
                    });
                } else {
                    merged.insert(name, entry);
                }
            }
        }
        Ok(Tables {
            tables: merged,
            duplicates,
        })
    }

    /// The closest definition of a single table, plus every overridden one.
    ///
    /// # Errors
    ///
    /// Returns [`Error::SectionNotTable`] when the value is not a table.
    pub fn single_with<A>(&self, access: &A, key: &str) -> Result<Single<A::Value>, Error>
    where
        A: TableAccess<Table = T>,
    {
        let mut selected = None;
        let mut overridden = Vec::new();
        for config in &self.files {
            let Some(body) = access.get(&config.data, key) else {
                continue;
            };
            if access.as_table(&body).is_none() {
                return Err(Error::SectionNotTable {
                    path: config.path.clone(),
                    key: key.to_owned(),
                });
            }
            let entry = SingleEntry {
                body,
                path: config.path.clone(),
            };
            if selected.is_none() {
                selected = Some(entry);
            } else {
                overridden.push(entry);
            }
        }
        Ok(Single {
            selected,
            overridden,
        })
    }

    /// Deep-merge every file, closest first, and report where each value came
    /// from.
    ///
    /// Tables merge key by key; for anything else the closest definition wins
    /// and every later one is reported in [`Setting::overridden`]. A dropped
    /// subtree is reported once, at the key where the shapes disagreed.
    #[must_use]
    pub fn overlay_with<A>(&self, access: &A) -> Overlay<A::Table, A::Value>
    where
        A: TableAccess<Table = T>,
    {
        let mut table = access.empty_table();
        let mut provenance: IndexMap<String, Provenance<A::Value>> = IndexMap::new();
        for config in &self.files {
            merge_table(
                access,
                &mut table,
                "",
                &config.data,
                &config.path,
                &mut provenance,
            );
        }
        let settings = provenance
            .into_iter()
            .filter(|(_, entry)| {
                access.as_table(&entry.value).is_none() || !entry.overridden.is_empty()
            })
            .map(|(key, entry)| Setting {
                key,
                value: entry.value,
                path: entry.path,
                overridden: entry.overridden,
            })
            .collect();
        Overlay { table, settings }
    }
}

/// The winning definition of one key path plus everything it beat.
struct Provenance<V> {
    value: V,
    path: PathBuf,
    overridden: Vec<Overridden<V>>,
}

/// Merge one file's table into `target`, recording provenance per key path.
fn merge_table<A: TableAccess>(
    access: &A,
    target: &mut A::Table,
    prefix: &str,
    source: &A::Table,
    path: &Path,
    provenance: &mut IndexMap<String, Provenance<A::Value>>,
) {
    for (key, value) in access.entries(source) {
        let full = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}.{key}")
        };
        match access.get(target, &key) {
            None => {
                provenance.insert(
                    full.clone(),
                    Provenance {
                        value: value.clone(),
                        path: path.to_path_buf(),
                        overridden: Vec::new(),
                    },
                );
                match access.as_table(&value) {
                    Some(source_table) => {
                        let mut merged = access.empty_table();
                        merge_table(access, &mut merged, &full, &source_table, path, provenance);
                        access.insert(target, key, access.table_into_value(merged));
                    }
                    None => access.insert(target, key, value),
                }
            }
            Some(existing) => {
                if let (Some(mut merged), Some(source_table)) =
                    (access.as_table(&existing), access.as_table(&value))
                {
                    merge_table(access, &mut merged, &full, &source_table, path, provenance);
                    access.insert(target, key, access.table_into_value(merged));
                } else {
                    let entry = provenance
                        .get_mut(&full)
                        .expect("a key in the merged table always has provenance");
                    entry.overridden.push(Overridden {
                        value,
                        path: path.to_path_buf(),
                    });
                }
            }
        }
    }
}

impl MergedConfig<toml::Table> {
    /// Named tables from every file; duplicates are reported, never silently
    /// overridden.
    ///
    /// # Errors
    ///
    /// Returns [`Error::SectionNotTable`] or [`Error::EntryNotTable`] when a
    /// value has the wrong shape.
    pub fn tables(&self, key: &str) -> Result<Tables<toml::Value>, Error> {
        self.tables_with(&TomlAccess, key)
    }

    /// The closest definition of a single table, plus every overridden one.
    ///
    /// # Errors
    ///
    /// Returns [`Error::SectionNotTable`] when the value is not a table.
    pub fn single(&self, key: &str) -> Result<Single<toml::Value>, Error> {
        self.single_with(&TomlAccess, key)
    }

    /// Deep-merge every file, closest first, and report where each value came
    /// from.
    #[must_use]
    pub fn overlay(&self) -> Overlay<toml::Table, toml::Value> {
        self.overlay_with(&TomlAccess)
    }
}

impl Overlay<toml::Table, toml::Value> {
    /// Resolve the relative paths of the given keys against their declaring
    /// files.
    ///
    /// Only the given keys are considered, because only the caller knows
    /// which of them are paths. A relative value is joined to the directory of
    /// the file that declared it; an absolute value is returned unchanged. A
    /// value that is not a string is left out of the result.
    #[must_use]
    pub fn resolve_paths(&self, keys: &BTreeSet<String>) -> Vec<ResolvedPath> {
        resolve_paths_with(&TomlAccess, &self.settings, keys)
    }
}

/// Resolve the relative paths of the given keys against their declaring files.
///
/// The result holds one entry per key whose winning value is a string.
pub fn resolve_paths_with<A, V>(
    access: &A,
    settings: &[Setting<V>],
    keys: &BTreeSet<String>,
) -> Vec<ResolvedPath>
where
    A: TableAccess<Value = V>,
{
    settings
        .iter()
        .filter(|setting| keys.contains(&setting.key))
        .filter_map(|setting| {
            let text = access.as_str(&setting.value)?;
            let value = Path::new(&text);
            let declaring = setting.path.as_path();
            let base = declaring
                .parent()
                .filter(|parent| !parent.as_os_str().is_empty());
            let resolved = match (base, value.is_relative()) {
                (Some(base), true) => Some(collapse(&base.join(value))),
                _ => None,
            };
            Some(ResolvedPath {
                key: setting.key.clone(),
                value: resolved.clone().unwrap_or_else(|| value.to_path_buf()),
                path: Some(declaring.to_path_buf()),
                resolved: resolved.is_some(),
            })
        })
        .collect()
}

/// Collapse the `..` segments of a path, without touching the file system.
fn collapse(path: &Path) -> PathBuf {
    let mut collapsed = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                collapsed.pop();
            }
            Component::CurDir => {}
            other => collapsed.push(other.as_os_str()),
        }
    }
    collapsed
}

/// Read every TOML file, keeping the order it was given in.
///
/// The first file in the list has the highest precedence: a key that several
/// files set keeps the value of the first one, and every later definition is
/// reported as overridden. `load([a, b])` and `load([b, a])` therefore return
/// different winners.
///
/// A file whose extension is not `toml` is rejected before it is read, so a
/// YAML file reports the unsupported format instead of a TOML parse error.
///
/// # Errors
///
/// Returns [`Error::Read`], [`Error::Parse`] or [`Error::UnsupportedFormat`]
/// with the failing path.
pub fn load(paths: &[PathBuf]) -> Result<MergedConfig<toml::Table>, Error> {
    let mut files = Vec::with_capacity(paths.len());
    for path in paths {
        if let Some(extension) = unsupported_extension(path) {
            return Err(Error::UnsupportedFormat {
                path: path.clone(),
                extension,
            });
        }
        let text = std::fs::read_to_string(path).map_err(|source| Error::Read {
            path: path.clone(),
            source,
        })?;
        let data = text.parse::<toml::Table>().map_err(|source| Error::Parse {
            path: path.clone(),
            source,
        })?;
        files.push(ConfigFile {
            path: path.clone(),
            data,
        });
    }
    Ok(MergedConfig { files })
}

/// The extension of a path, when it names a format the library cannot read.
///
/// A path without an extension is read as TOML, and so is a hidden `.toml`.
fn unsupported_extension(path: &Path) -> Option<String> {
    let extension = path.extension()?.to_str()?;
    if extension.is_empty() || extension.eq_ignore_ascii_case("toml") {
        return None;
    }
    Some(format!(".{extension}"))
}

/// Interpolate the `${VAR}` placeholders of every string value.
///
/// Only string values are interpolated; a number, a boolean or a datetime is
/// left alone. `${VAR}` is replaced by the value of `VAR`, `${VAR:-default}`
/// by the value of `VAR` or by `default` when the variable is unset or empty,
/// and `$${VAR}` is the literal `${VAR}`.
///
/// With `strict`, a variable that is unset and has no default is an error that
/// names the variable and the file. Without it, the placeholder is left in
/// place.
///
/// # Errors
///
/// Returns [`Error::UnresolvedVariable`] with the failing path.
pub fn interpolate_with(
    files: &mut [ConfigFile<toml::Table>],
    resolve: &dyn Fn(&str) -> Option<String>,
    strict: bool,
) -> Result<(), Error> {
    for file in files {
        let path = file.path.clone();
        for (_, value) in &mut file.data {
            interpolate_value(value, &path, resolve, strict)?;
        }
    }
    Ok(())
}

/// Interpolate the `${VAR}` placeholders of every string value, using the
/// process environment.
///
/// # Errors
///
/// Returns [`Error::UnresolvedVariable`] with the failing path.
pub fn interpolate(files: &mut [ConfigFile<toml::Table>], strict: bool) -> Result<(), Error> {
    let resolve = |name: &str| std::env::var(name).ok();
    interpolate_with(files, &resolve, strict)
}

/// Interpolate one value and everything below it.
fn interpolate_value(
    value: &mut toml::Value,
    path: &Path,
    resolve: &dyn Fn(&str) -> Option<String>,
    strict: bool,
) -> Result<(), Error> {
    match value {
        toml::Value::String(text) => {
            *text = expand(text, path, resolve, strict)?;
        }
        toml::Value::Array(items) => {
            for item in items {
                interpolate_value(item, path, resolve, strict)?;
            }
        }
        toml::Value::Table(table) => {
            for (_, item) in table.iter_mut() {
                interpolate_value(item, path, resolve, strict)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Expand the `${VAR}` placeholders of a string.
fn expand(
    text: &str,
    path: &Path,
    resolve: &dyn Fn(&str) -> Option<String>,
    strict: bool,
) -> Result<String, Error> {
    let bytes = text.as_bytes();
    let mut expanded = String::with_capacity(text.len());
    let mut index = 0;
    while index < bytes.len() {
        let character = text[index..]
            .chars()
            .next()
            .expect("a non-empty slice starts with a character");
        if bytes[index] == b'$' && bytes.get(index + 1) == Some(&b'$') {
            expanded.push('$');
            index += 2;
        } else if bytes[index] == b'$' && bytes.get(index + 1) == Some(&b'{') {
            let body = index + 2;
            let Some(offset) = text[body..].find('}') else {
                expanded.push_str(&text[index..]);
                return Ok(expanded);
            };
            let inner = &text[body..body + offset];
            index = body + offset + 1;
            if let Some(value) = placeholder(inner, path, resolve, strict)? {
                expanded.push_str(&value);
            } else {
                expanded.push_str("${");
                expanded.push_str(inner);
                expanded.push('}');
            }
        } else {
            expanded.push(character);
            index += character.len_utf8();
        }
    }
    Ok(expanded)
}

/// The value of a `${...}` placeholder, when it has one.
fn placeholder(
    inner: &str,
    path: &Path,
    resolve: &dyn Fn(&str) -> Option<String>,
    strict: bool,
) -> Result<Option<String>, Error> {
    let (name, default) = match inner.split_once(":-") {
        Some((name, default)) => (name, Some(default)),
        None => (inner, None),
    };
    if name.is_empty() {
        return Ok(None);
    }
    match resolve(name) {
        Some(value) if value.is_empty() => match default {
            Some(default) => Ok(Some(default.to_owned())),
            None => Ok(Some(value)),
        },
        Some(value) => Ok(Some(value)),
        None => match default {
            Some(default) => Ok(Some(default.to_owned())),
            None if strict => Err(Error::UnresolvedVariable {
                path: path.to_path_buf(),
                name: name.to_owned(),
            }),
            None => Ok(None),
        },
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::assert_is_empty)]
    use std::path::Path;

    use super::*;

    fn write(path: &Path, text: &str) -> PathBuf {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
        std::fs::write(path, text).expect("write file");
        path.to_path_buf()
    }

    #[test]
    fn loads_in_order_and_merges_tables() {
        let temp = tempfile::tempdir().expect("tempdir");
        let first = write(
            &temp.path().join("a.toml"),
            "[groups.x]\nsources = ['one']\n",
        );
        let second = write(
            &temp.path().join("b.toml"),
            "[groups.y]\nsources = ['two']\n",
        );
        let merged = load(&[first.clone(), second.clone()]).expect("load");
        assert_eq!(
            merged
                .files
                .iter()
                .map(|file| &file.path)
                .collect::<Vec<_>>(),
            vec![&first, &second]
        );
        let tables = merged.tables("groups").expect("tables");
        assert_eq!(
            tables.tables.keys().cloned().collect::<Vec<_>>(),
            vec!["x", "y"]
        );
        assert_eq!(
            tables.tables["x"].body["sources"]
                .as_array()
                .expect("array"),
            &vec![toml::Value::String("one".to_owned())]
        );
        assert_eq!(tables.tables["x"].path, first);
        assert!(tables.duplicates.is_empty());
    }

    #[test]
    fn reports_duplicate_tables() {
        let temp = tempfile::tempdir().expect("tempdir");
        let first = write(
            &temp.path().join("a.toml"),
            "[groups.x]\nsources = ['one']\n",
        );
        let second = write(
            &temp.path().join("b.toml"),
            "[groups.x]\nsources = ['two']\n",
        );
        let merged = load(&[first.clone(), second.clone()]).expect("load");
        let tables = merged.tables("groups").expect("tables");
        assert_eq!(tables.duplicates.len(), 1);
        assert_eq!(tables.duplicates[0].name, "x");
        assert_eq!(tables.duplicates[0].kept.path, first);
        assert_eq!(tables.duplicates[0].dropped.path, second);
    }

    #[test]
    fn selects_the_closest_single_table() {
        let temp = tempfile::tempdir().expect("tempdir");
        let first = write(&temp.path().join("a.toml"), "[skillset]\nname = 'first'\n");
        let second = write(&temp.path().join("b.toml"), "[skillset]\nname = 'second'\n");
        let merged = load(&[first.clone(), second]).expect("load");
        let single = merged.single("skillset").expect("single");
        assert_eq!(
            single.selected.expect("selected").body["name"].as_str(),
            Some("first")
        );
        assert_eq!(single.overridden.len(), 1);
        assert_eq!(single.overridden[0].body["name"].as_str(), Some("second"));
    }

    #[test]
    fn reports_wrong_shapes_with_the_path() {
        let temp = tempfile::tempdir().expect("tempdir");
        let section = write(&temp.path().join("section.toml"), "groups = 'x'\n");
        let entry = write(&temp.path().join("entry.toml"), "groups = { x = 1 }\n");
        let single = write(&temp.path().join("single.toml"), "skillset = 'x'\n");
        let merged = load(std::slice::from_ref(&section)).expect("load");
        let error = merged.tables("groups").expect_err("section error");
        assert!(error.to_string().contains(&section.display().to_string()));
        assert!(error.to_string().contains("[groups] must be a table"));
        let merged = load(std::slice::from_ref(&entry)).expect("load");
        let error = merged.tables("groups").expect_err("entry error");
        assert!(error.to_string().contains("groups.x must be a table"));
        let merged = load(&[single]).expect("load");
        let error = merged.single("skillset").expect_err("single error");
        assert!(error.to_string().contains("[skillset] must be a table"));
    }

    #[test]
    fn reports_read_and_parse_errors_with_the_path() {
        let temp = tempfile::tempdir().expect("tempdir");
        let directory = temp.path().to_path_buf();
        let error = load(&[directory]).expect_err("read error");
        assert!(error.to_string().starts_with("cannot read "));
        let bad = write(&temp.path().join("bad.toml"), "not = [valid\n");
        let error = load(std::slice::from_ref(&bad)).expect_err("parse error");
        assert!(error.to_string().starts_with(&bad.display().to_string()));
    }

    #[test]
    fn rejects_files_that_are_not_toml() {
        let temp = tempfile::tempdir().expect("tempdir");
        let yaml = write(&temp.path().join("c.yaml"), "crawl:\n");
        let error = load(std::slice::from_ref(&yaml)).expect_err("format error");
        assert!(
            error
                .to_string()
                .contains("unsupported config format '.yaml'")
        );
        assert!(error.to_string().contains("only TOML is supported"));
        assert!(error.to_string().contains(&yaml.display().to_string()));

        let json = write(&temp.path().join("c.json"), "{}\n");
        let error = load(std::slice::from_ref(&json)).expect_err("format error");
        assert!(
            error
                .to_string()
                .contains("unsupported config format '.json'")
        );

        // A file without an extension and a hidden `.toml` are still TOML.
        let plain = write(&temp.path().join("config"), "a = 1\n");
        assert_eq!(
            load(std::slice::from_ref(&plain))
                .expect("load")
                .files
                .len(),
            1
        );
        let hidden = write(&temp.path().join(".toml"), "a = 1\n");
        assert_eq!(
            load(std::slice::from_ref(&hidden))
                .expect("load")
                .files
                .len(),
            1
        );
    }

    #[test]
    fn resolves_relative_paths_against_the_declaring_file() {
        let temp = tempfile::tempdir().expect("tempdir");
        // The absolute path is built from the temporary directory, because a
        // path like `/srv/cache` is rooted but not absolute on Windows.
        let absolute = temp.path().join("srv").join("cache");
        let project = write(
            &temp.path().join("project/config.toml"),
            &format!(
                "[cache]\ndir = '.cache'\nabs = '{}'\nport = 8080\n",
                absolute.display()
            ),
        );
        let user = write(
            &temp.path().join("home/.config/app/config.toml"),
            "[cache]\ndir = 'cache'\n",
        );
        let merged = load(&[project.clone(), user]).expect("load");
        let overlay = merged.overlay();
        let keys: BTreeSet<String> = ["cache.dir", "cache.abs", "cache.port"]
            .iter()
            .map(|key| (*key).to_owned())
            .collect();
        let resolved = overlay.resolve_paths(&keys);
        assert_eq!(resolved.len(), 2);
        assert_eq!(resolved[0].key, "cache.dir");
        assert!(resolved[0].resolved);
        assert_eq!(
            resolved[0].value,
            temp.path().join("project/.cache"),
            "the value resolves against the file that declared it"
        );
        assert_eq!(resolved[0].path, Some(project.clone()));
        assert_eq!(resolved[1].key, "cache.abs");
        assert!(!resolved[1].resolved);
        assert_eq!(resolved[1].value, absolute);
    }

    #[test]
    fn collapses_parent_segments_and_skips_keys_without_a_string() {
        let temp = tempfile::tempdir().expect("tempdir");
        let file = write(
            &temp.path().join("project/config.toml"),
            "[cache]\ndir = '../shared/cache'\nport = 8080\n",
        );
        let merged = load(&[file]).expect("load");
        let overlay = merged.overlay();
        let keys: BTreeSet<String> = ["cache.dir", "cache.port", "other.key"]
            .iter()
            .map(|key| (*key).to_owned())
            .collect();
        let resolved = overlay.resolve_paths(&keys);
        assert_eq!(resolved.len(), 1);
        assert_eq!(resolved[0].value, temp.path().join("shared/cache"));
        assert_eq!(
            resolved[0].path,
            Some(temp.path().join("project/config.toml"))
        );
    }

    #[test]
    fn collapses_the_current_directory_segment() {
        let temp = tempfile::tempdir().expect("tempdir");
        let file = write(
            &temp.path().join("project/config.toml"),
            "[cache]\ndir = './cache'\n",
        );
        let merged = load(&[file]).expect("load");
        let overlay = merged.overlay();
        let keys: BTreeSet<String> = ["cache.dir"].iter().map(|key| (*key).to_owned()).collect();
        let resolved = overlay.resolve_paths(&keys);
        assert_eq!(resolved[0].value, temp.path().join("project/cache"));
        assert_eq!(collapse(Path::new("./cache")), PathBuf::from("cache"));
    }

    #[test]
    fn resolves_nothing_without_a_file_origin() {
        let settings = vec![Setting {
            key: "cache.dir".to_owned(),
            value: toml::Value::String(".cache".to_owned()),
            path: PathBuf::from("config.toml"),
            overridden: Vec::new(),
        }];
        let keys: BTreeSet<String> = ["cache.dir"].iter().map(|key| (*key).to_owned()).collect();
        let resolved = resolve_paths_with(&TomlAccess, &settings, &keys);
        assert_eq!(resolved.len(), 1);
        assert!(!resolved[0].resolved);
        assert_eq!(resolved[0].value, PathBuf::from(".cache"));
        assert_eq!(resolved[0].path, Some(PathBuf::from("config.toml")));
    }

    #[test]
    fn interpolates_string_values() {
        let temp = tempfile::tempdir().expect("tempdir");
        let path = write(
            &temp.path().join("a.toml"),
            "[tools]\nnode = '${NODE}'\nport = 8080\nwhen = true\n",
        );
        let mut merged = load(&[path]).expect("load");
        interpolate_with(
            &mut merged.files,
            &|name| (name == "NODE").then(|| "25".to_owned()),
            true,
        )
        .expect("interpolate");
        let table = &merged.files[0].data;
        assert_eq!(table["tools"]["node"].as_str(), Some("25"));
        assert_eq!(table["tools"]["port"].as_integer(), Some(8080));
        assert_eq!(table["tools"]["when"].as_bool(), Some(true));
    }

    #[test]
    fn interpolates_defaults_escapes_and_nested_values() {
        let temp = tempfile::tempdir().expect("tempdir");
        let path = write(
            &temp.path().join("a.toml"),
            "[a]\nx = '${SET}'\ny = '${UNSET:-fallback}'\nz = '$${LITERAL}'\nw = 'prefix ${SET} suffix'\n",
        );
        let mut merged = load(&[path]).expect("load");
        interpolate_with(
            &mut merged.files,
            &|name| (name == "SET").then(|| "value".to_owned()),
            true,
        )
        .expect("interpolate");
        let table = &merged.files[0].data;
        assert_eq!(table["a"]["x"].as_str(), Some("value"));
        assert_eq!(table["a"]["y"].as_str(), Some("fallback"));
        assert_eq!(table["a"]["z"].as_str(), Some("${LITERAL}"));
        assert_eq!(table["a"]["w"].as_str(), Some("prefix value suffix"));
    }

    #[test]
    fn reports_an_unset_variable() {
        let temp = tempfile::tempdir().expect("tempdir");
        let path = write(&temp.path().join("a.toml"), "x = '${MISSING}'\n");
        let mut merged = load(std::slice::from_ref(&path)).expect("load");
        let error = interpolate_with(&mut merged.files, &|_| None, true).expect_err("strict");
        assert!(error.to_string().contains("MISSING is not set"));
        assert!(error.to_string().contains(&path.display().to_string()));

        let mut lenient = load(&[path]).expect("load");
        interpolate_with(&mut lenient.files, &|_| None, false).expect("lenient");
        assert_eq!(lenient.files[0].data["x"].as_str(), Some("${MISSING}"));
    }

    #[test]
    fn interpolates_arrays_and_nested_tables() {
        let temp = tempfile::tempdir().expect("tempdir");
        let path = write(
            &temp.path().join("a.toml"),
            "items = ['${SET}', 'plain']\n\n[deep.nest]\nkey = '${SET}'\n",
        );
        let mut merged = load(&[path]).expect("load");
        interpolate_with(
            &mut merged.files,
            &|name| (name == "SET").then(|| "value".to_owned()),
            true,
        )
        .expect("interpolate");
        let table = &merged.files[0].data;
        assert_eq!(table["items"][0].as_str(), Some("value"));
        assert_eq!(table["items"][1].as_str(), Some("plain"));
        assert_eq!(table["deep"]["nest"]["key"].as_str(), Some("value"));
    }

    #[test]
    fn reads_the_process_environment() {
        let temp = tempfile::tempdir().expect("tempdir");
        let path = write(
            &temp.path().join("a.toml"),
            "x = '${CONFIG_HIERARCHY_UNSET_VARIABLE_42}'\n",
        );
        let mut merged = load(&[path]).expect("load");
        let error = interpolate(&mut merged.files, true).expect_err("strict");
        assert!(
            error
                .to_string()
                .contains("CONFIG_HIERARCHY_UNSET_VARIABLE_42")
        );
    }

    #[test]
    fn interpolates_unusual_placeholders() {
        let temp = tempfile::tempdir().expect("tempdir");
        let path = write(
            &temp.path().join("a.toml"),
            "a = '${UNCLOSED'\nb = '${:-default}'\nc = '${EMPTY}'\nd = '${EMPTY:-fallback}'\n",
        );
        let mut merged = load(&[path]).expect("load");
        interpolate_with(
            &mut merged.files,
            &|name| (name == "EMPTY").then(String::new),
            true,
        )
        .expect("interpolate");
        let table = &merged.files[0].data;
        assert_eq!(table["a"].as_str(), Some("${UNCLOSED"));
        assert_eq!(table["b"].as_str(), Some("${:-default}"));
        assert_eq!(table["c"].as_str(), Some(""));
        assert_eq!(table["d"].as_str(), Some("fallback"));
    }

    #[test]
    fn wraps_existing_files_without_reparsing() {
        let merged = MergedConfig::new(vec![ConfigFile {
            path: PathBuf::from("a.toml"),
            data: toml::Table::new(),
        }]);
        assert_eq!(merged.files.len(), 1);
        assert_eq!(merged.files[0].path, Path::new("a.toml"));
    }

    #[test]
    fn empty_configuration_has_no_tables() {
        let temp = tempfile::tempdir().expect("tempdir");
        let path = write(&temp.path().join("a.toml"), "");
        let merged = load(&[path]).expect("load");
        assert!(merged.tables("groups").expect("tables").tables.is_empty());
        assert!(
            merged
                .tables("groups")
                .expect("tables")
                .duplicates
                .is_empty()
        );
        assert!(
            merged
                .single("skillset")
                .expect("single")
                .selected
                .is_none()
        );
        assert!(
            merged
                .single("skillset")
                .expect("single")
                .overridden
                .is_empty()
        );
    }

    #[test]
    fn overlays_values_and_reports_every_override() {
        let temp = tempfile::tempdir().expect("tempdir");
        let first = write(&temp.path().join("a.toml"), "[tools]\nnode = '25'\n");
        let second = write(
            &temp.path().join("b.toml"),
            "[tools]\nnode = '24'\npython = '3.13'\n",
        );
        let third = write(&temp.path().join("c.toml"), "[tools]\nnode = '22'\n");
        let overlay = load(&[first.clone(), second.clone(), third.clone()])
            .expect("load")
            .overlay();

        assert_eq!(overlay.table["tools"]["node"].as_str(), Some("25"));
        assert_eq!(overlay.table["tools"]["python"].as_str(), Some("3.13"));
        assert_eq!(
            overlay
                .settings
                .iter()
                .map(|setting| setting.key.as_str())
                .collect::<Vec<_>>(),
            vec!["tools.node", "tools.python"]
        );

        let node = &overlay.settings[0];
        assert_eq!(node.path, first);
        assert_eq!(node.value.as_str(), Some("25"));
        assert_eq!(
            node.overridden
                .iter()
                .map(|entry| (entry.value.as_str().expect("string"), entry.path.clone()))
                .collect::<Vec<_>>(),
            vec![("24", second.clone()), ("22", third)]
        );

        let python = &overlay.settings[1];
        assert_eq!(python.path, second);
        assert!(python.overridden.is_empty());
    }

    #[test]
    fn reports_dropped_subtrees_where_the_shapes_disagree() {
        let temp = tempfile::tempdir().expect("tempdir");
        let leaf_first = write(&temp.path().join("a.toml"), "[tools]\nnode = '25'\n");
        let table_second = write(
            &temp.path().join("b.toml"),
            "[tools.node]\nversion = '24'\n",
        );
        let overlay = load(&[leaf_first.clone(), table_second.clone()])
            .expect("load")
            .overlay();
        assert_eq!(overlay.table["tools"]["node"].as_str(), Some("25"));
        assert_eq!(overlay.settings.len(), 1);
        let setting = &overlay.settings[0];
        assert_eq!(setting.key, "tools.node");
        assert_eq!(setting.path, leaf_first);
        assert_eq!(setting.overridden.len(), 1);
        assert_eq!(setting.overridden[0].path, table_second);
        assert!(setting.overridden[0].value.is_table());

        let table_first = write(
            &temp.path().join("c.toml"),
            "[tools.node]\nversion = '25'\n",
        );
        let leaf_second = write(&temp.path().join("d.toml"), "[tools]\nnode = '24'\n");
        let overlay = load(&[table_first.clone(), leaf_second.clone()])
            .expect("load")
            .overlay();
        assert_eq!(
            overlay.table["tools"]["node"]["version"].as_str(),
            Some("25")
        );
        assert_eq!(
            overlay
                .settings
                .iter()
                .map(|setting| setting.key.as_str())
                .collect::<Vec<_>>(),
            vec!["tools.node", "tools.node.version"]
        );
        assert_eq!(overlay.settings[0].path, table_first);
        assert_eq!(overlay.settings[0].overridden.len(), 1);
        assert_eq!(overlay.settings[0].overridden[0].path, leaf_second);
        assert_eq!(overlay.settings[1].path, table_first);
        assert!(overlay.settings[1].overridden.is_empty());
    }

    #[test]
    fn overlays_an_empty_configuration() {
        let overlay = load(&[]).expect("load").overlay();
        assert!(overlay.table.is_empty());
        assert!(overlay.settings.is_empty());
    }
}
