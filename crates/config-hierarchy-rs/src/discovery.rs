//! Discover and expand configuration paths.
//!
//! The layout follows mise: project files first, then the project config
//! directory, then the per-user directory, then the system directory. Within
//! one directory a hidden or `.local` variant outranks its shared file, and in
//! a drop-in directory the alphabetically last fragment outranks earlier ones.
//! Every project file keeps its own group, so the variants of the first file
//! rank above the shared file of the second one. With `search_parents`,
//! project candidates are collected from the working directory up to the
//! filesystem root, closest first.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::error::Error;

/// Which part of the hierarchy a location belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Files in or under the working directory.
    Project,
    /// Files under the user's home directory.
    User,
    /// Files that apply to every user on the machine.
    System,
}

impl Scope {
    /// The scope name used in reports.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::User => "user",
            Self::System => "system",
        }
    }
}

/// One place the hierarchy looks, whether or not a file exists there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    /// Candidate path.
    pub path: PathBuf,
    /// Part of the hierarchy the path belongs to.
    pub scope: Scope,
    /// `true` for a hidden or `.local` variant of a shared file.
    pub local: bool,
    /// `true` for a fragment inside a drop-in directory.
    pub dropin: bool,
}

/// A mise-style layout: project files, project config, user config, system config.
///
/// `project_dirs` and `user_dirs` are relative to the working directory and the
/// home directory respectively; `system_dirs` are absolute. `project_files` are
/// relative to the working directory and take precedence over everything else.
///
/// A scope may have several directories. They are searched in the order given,
/// and the first one is the target of [`Self::writable_location`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hierarchy {
    /// Directories under the working directory that hold `entry` and `dropins`.
    pub project_dirs: Vec<PathBuf>,
    /// Directories under the home directory that hold `entry` and `dropins`.
    ///
    /// A relative directory is resolved against the home directory; an
    /// absolute one is used as it is, which is how the XDG config home
    /// reaches the user scope.
    pub user_dirs: Vec<PathBuf>,
    /// Machine-wide directories that hold `entry` and `dropins`.
    pub system_dirs: Vec<PathBuf>,
    /// Extra project files, relative to the working directory, closest first.
    pub project_files: Vec<String>,
    /// Main file name inside the project, user and system directories.
    pub entry: String,
    /// Drop-in directory name inside the project, user and system directories.
    pub dropins: String,
    /// Walk from the working directory up to the filesystem root.
    pub search_parents: bool,
}

impl Hierarchy {
    /// Create a hierarchy with `config.toml` and `conf.d` defaults.
    ///
    /// Each argument is a sequence of directories for its scope, searched in
    /// the order given.
    #[must_use]
    pub fn new<I, J, P, Q>(project_dirs: I, user_dirs: J) -> Self
    where
        I: IntoIterator<Item = P>,
        J: IntoIterator<Item = Q>,
        P: Into<PathBuf>,
        Q: Into<PathBuf>,
    {
        Self {
            project_dirs: project_dirs.into_iter().map(Into::into).collect(),
            user_dirs: user_dirs.into_iter().map(Into::into).collect(),
            system_dirs: Vec::new(),
            project_files: Vec::new(),
            entry: "config.toml".to_owned(),
            dropins: "conf.d".to_owned(),
            search_parents: false,
        }
    }

    /// The default layout for an application called `name`.
    ///
    /// Project and user config live in `.config/<name>/`; the machine-wide
    /// config lives in `/etc/<name>/`; the project also has `<name>.toml`
    /// and `.config/<name>.toml` files. Parent directories are searched.
    ///
    /// The user scope honours `XDG_CONFIG_HOME`: when it names an absolute
    /// path, the user config lives in `<XDG_CONFIG_HOME>/<name>/` instead of
    /// `~/.config/<name>/`.
    ///
    /// [`Self::with_parent_search`] stops the parent search and
    /// [`Self::without_system_dir`] drops the machine-wide scope.
    #[must_use]
    pub fn for_app(name: &str) -> Self {
        Self::for_app_with_xdg(name, xdg_config_home())
    }

    /// The default layout for `name` with an explicit XDG config home.
    ///
    /// `xdg` of [`None`] keeps the user config in `~/.config/<name>/`.
    #[must_use]
    pub fn for_app_with_xdg(name: &str, xdg: Option<PathBuf>) -> Self {
        Self::for_app_in_with_xdg(name, "/etc", xdg)
    }

    /// The default layout for `name` with a custom machine-wide root.
    ///
    /// The user scope honours `XDG_CONFIG_HOME` as well.
    #[must_use]
    pub fn for_app_in(name: &str, system_root: impl Into<PathBuf>) -> Self {
        Self::for_app_in_with_xdg(name, system_root, xdg_config_home())
    }

    /// The default layout for `name` with a custom machine-wide root and an
    /// explicit XDG config home.
    ///
    /// `xdg` of [`None`] keeps the user config in `~/.config/<name>/`.
    #[must_use]
    pub fn for_app_in_with_xdg(
        name: &str,
        system_root: impl Into<PathBuf>,
        xdg: Option<PathBuf>,
    ) -> Self {
        let system_root: PathBuf = system_root.into();
        let user_dir = match xdg {
            Some(root) => root.join(name),
            None => PathBuf::from(".config").join(name),
        };
        Self::new([PathBuf::from(".config").join(name)], [user_dir])
            .with_project_files([format!("{name}.toml"), format!(".config/{name}.toml")])
            .with_system_dirs([system_root.join(name)])
            .with_parent_search(true)
    }

    /// Also look for project config in every parent directory.
    ///
    /// The working directory is searched first, then its parent, and so on up
    /// to the filesystem root. This matches how mise finds a project config
    /// above the current directory.
    #[must_use]
    pub fn with_parent_search(mut self, search_parents: bool) -> Self {
        self.search_parents = search_parents;
        self
    }

    /// Add machine-wide directories, the lowest-precedence scope.
    #[must_use]
    pub fn with_system_dirs<I, S>(mut self, system_dirs: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<PathBuf>,
    {
        self.system_dirs = system_dirs.into_iter().map(Into::into).collect();
        self
    }

    /// Drop the machine-wide scope, leaving project and user scopes only.
    #[must_use]
    pub fn without_system_dir(mut self) -> Self {
        self.system_dirs.clear();
        self
    }

    /// Set the project directories, relative to the working directory.
    #[must_use]
    pub fn with_project_dirs<I, S>(mut self, project_dirs: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<PathBuf>,
    {
        self.project_dirs = project_dirs.into_iter().map(Into::into).collect();
        self
    }

    /// Set the user directories, relative to the home directory.
    #[must_use]
    pub fn with_user_dirs<I, S>(mut self, user_dirs: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<PathBuf>,
    {
        self.user_dirs = user_dirs.into_iter().map(Into::into).collect();
        self
    }

    /// Set the extra project files, relative to the working directory.
    #[must_use]
    pub fn with_project_files<I, S>(mut self, project_files: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.project_files = project_files.into_iter().map(Into::into).collect();
        self
    }

    /// Discover existing files using the process working and home directories.
    ///
    /// # Errors
    ///
    /// Returns [`Error::CurrentDir`] or [`Error::NoHomeDir`] when the default
    /// locations cannot be resolved.
    pub fn discover(&self) -> Result<Vec<PathBuf>, Error> {
        let cwd = std::env::current_dir().map_err(Error::CurrentDir)?;
        let home = home_dir().ok_or(Error::NoHomeDir)?;
        Ok(self.discover_in(&cwd, &home))
    }

    /// Discover existing files in precedence order, closest first.
    ///
    /// This is the explicit-path variant of [`Self::discover`], used by callers
    /// that already resolved the working and home directories.
    #[must_use]
    pub fn discover_in(&self, cwd: &Path, home: &Path) -> Vec<PathBuf> {
        self.locations_in(cwd, home)
            .into_iter()
            .filter(|location| location.path.is_file())
            .map(|location| location.path)
            .collect()
    }

    /// Every candidate location in precedence order, closest first, whether or
    /// not a file exists there.
    #[must_use]
    pub fn locations_in(&self, cwd: &Path, home: &Path) -> Vec<Location> {
        let mut locations = Vec::new();
        let mut directory = Some(cwd);
        while let Some(base) = directory {
            locations.extend(named_locations(base, &self.project_files, Scope::Project));
            for project_dir in &self.project_dirs {
                locations.extend(directory_locations(
                    &base.join(project_dir),
                    &self.entry,
                    &self.dropins,
                    Scope::Project,
                ));
            }
            directory = if self.search_parents {
                base.parent()
            } else {
                None
            };
        }
        for user_dir in &self.user_dirs {
            locations.extend(directory_locations(
                &home.join(user_dir),
                &self.entry,
                &self.dropins,
                Scope::User,
            ));
        }
        for system_dir in &self.system_dirs {
            locations.extend(directory_locations(
                system_dir,
                &self.entry,
                &self.dropins,
                Scope::System,
            ));
        }
        dedup_locations(locations)
    }

    /// Expand explicit files or directories, keeping their order.
    ///
    /// A directory expands to its `entry` with its local variants, then every
    /// sibling `*.toml` fragment, then its `dropins/*.toml` fragments.
    /// Duplicate paths are removed while preserving the first occurrence.
    ///
    /// # Errors
    ///
    /// Returns [`Error::MissingPath`] when an explicit entry does not exist.
    pub fn expand(&self, entries: &[PathBuf]) -> Result<Vec<PathBuf>, Error> {
        expand(&self.entry, &self.dropins, entries)
    }

    /// The shared entry file of a scope: the file a write belongs in.
    ///
    /// The target is never a local variant and never a drop-in fragment. It is
    /// the entry of the first configured directory of the scope, and [`None`]
    /// when the scope is not part of the layout.
    #[must_use]
    pub fn writable_location(&self, scope: Scope, cwd: &Path, home: &Path) -> Option<PathBuf> {
        let directory = match scope {
            Scope::Project => cwd.join(self.project_dirs.first()?),
            Scope::User => home.join(self.user_dirs.first()?),
            Scope::System => self.system_dirs.first()?.clone(),
        };
        Some(directory.join(&self.entry))
    }
}

/// Expand explicit files or directories, keeping their order.
///
/// # Errors
///
/// Returns [`Error::MissingPath`] when an explicit entry does not exist.
pub fn expand(entry: &str, dropins: &str, entries: &[PathBuf]) -> Result<Vec<PathBuf>, Error> {
    let mut files = Vec::new();
    for path in entries {
        if path.is_dir() {
            files.extend(
                directory_candidates(path, entry, dropins, true)
                    .into_iter()
                    .map(|(path, _, _)| path)
                    .filter(|candidate| candidate.is_file()),
            );
        } else if path.is_file() {
            files.push(path.clone());
        } else {
            return Err(Error::MissingPath(path.clone()));
        }
    }
    Ok(dedup(files))
}

/// The hidden and `.local` variants of a shared file name, closest first.
///
/// `myapp.toml` yields `.myapp.local.toml`, then `myapp.local.toml`, then
/// `.myapp.toml`; a name that is not a plain shared `*.toml` file yields
/// nothing.
fn local_variants(name: &str) -> Vec<String> {
    let Some(stem) = toml_stem(name) else {
        return Vec::new();
    };
    if stem.starts_with('.') || local_base(stem).is_some() {
        return Vec::new();
    }
    vec![
        format!(".{stem}.local.toml"),
        format!("{stem}.local.toml"),
        format!(".{stem}.toml"),
    ]
}

/// The fragment base of a stem that carries the `.local` marker.
fn local_base(stem: &str) -> Option<&str> {
    let (base, marker) = stem.rsplit_once('.')?;
    if base.is_empty() || !marker.eq_ignore_ascii_case("local") {
        return None;
    }
    Some(base)
}

/// Named files in one directory: each name with its local variants, closest
/// first.
///
/// Every name keeps its own group, so a local variant outranks the shared
/// file it belongs to without outranking the shared file of another name that
/// was given a higher position.
fn named_locations(directory: &Path, names: &[String], scope: Scope) -> Vec<Location> {
    let mut locations = Vec::new();
    for name in names {
        for variant in local_variants(name) {
            locations.push(location(directory.join(variant), scope, true, false));
        }
        locations.push(location(directory.join(name), scope, false, false));
    }
    locations
}

/// The entry file with its local variants, then the drop-in fragments.
fn directory_locations(
    directory: &Path,
    entry: &str,
    dropins: &str,
    scope: Scope,
) -> Vec<Location> {
    directory_candidates(directory, entry, dropins, false)
        .into_iter()
        .map(|(path, local, dropin)| location(path, scope, local, dropin))
        .collect()
}

/// Candidate files of one config directory, closest first.
///
/// `siblings` adds the `*.toml` files beside the entry, which discovery never
/// reads but explicit directory expansion does.
fn directory_candidates(
    directory: &Path,
    entry: &str,
    dropins: &str,
    siblings: bool,
) -> Vec<(PathBuf, bool, bool)> {
    let mut candidates: Vec<(PathBuf, bool, bool)> = Vec::new();
    for (path, local) in entry_candidates(directory, entry) {
        candidates.push((path, local, false));
    }
    if siblings {
        let reserved = reserved_names(entry);
        for (path, local) in fragment_candidates(directory) {
            let name = file_name(&path);
            if !reserved.iter().any(|reserved| name_eq(&name, reserved)) {
                candidates.push((path, local, false));
            }
        }
    }
    for (path, local) in fragment_candidates(&directory.join(dropins)) {
        candidates.push((path, local, true));
    }
    candidates
}

/// The entry file and its local variants, closest first.
fn entry_candidates(directory: &Path, entry: &str) -> Vec<(PathBuf, bool)> {
    let mut candidates = Vec::new();
    for variant in local_variants(entry) {
        candidates.push((directory.join(variant), true));
    }
    candidates.push((directory.join(entry), false));
    candidates
}

/// The names [`entry_candidates`] already covers.
fn reserved_names(entry: &str) -> Vec<String> {
    let mut names = local_variants(entry);
    names.push(entry.to_owned());
    names
}

/// One fragment file and how it ranks against the others in its directory.
struct Fragment {
    base: String,
    rank: u8,
    path: PathBuf,
}

/// The `*.toml` fragments of a directory, closest first.
///
/// The alphabetically last fragment wins, and a local variant stays in its
/// fragment's slot, above the shared file it belongs to.
fn fragment_candidates(directory: &Path) -> Vec<(PathBuf, bool)> {
    let mut fragments = Vec::new();
    for path in matching_toml(directory) {
        let name = file_name(&path);
        let Some((base, rank)) = classify(&name) else {
            continue;
        };
        fragments.push(Fragment { base, rank, path });
    }
    fragments.sort_by(|left, right| {
        compare_names(&right.base, &left.base).then(right.rank.cmp(&left.rank))
    });
    fragments
        .into_iter()
        .map(|fragment| (fragment.path, fragment.rank > 0))
        .collect()
}

/// Split a `*.toml` file name into its fragment base and its local rank.
///
/// Rank 3 is `.base.local.toml`, rank 2 is `base.local.toml`, rank 1 is the
/// hidden `.base.toml`, and rank 0 is the shared `base.toml`.
fn classify(name: &str) -> Option<(String, u8)> {
    let stem = toml_stem(name)?;
    if stem == "." {
        return None;
    }
    if let Some(rest) = stem.strip_prefix('.') {
        if let Some(base) = local_base(rest) {
            return Some((base.to_owned(), 3));
        }
        return Some((rest.to_owned(), 1));
    }
    if let Some(base) = local_base(stem) {
        return Some((base.to_owned(), 2));
    }
    Some((stem.to_owned(), 0))
}

/// The part of a file name before its `.toml` extension.
fn toml_stem(name: &str) -> Option<&str> {
    if !name.to_ascii_lowercase().ends_with(".toml") {
        return None;
    }
    let stem = &name[..name.len() - ".toml".len()];
    if stem.is_empty() {
        return None;
    }
    Some(stem)
}

fn location(path: PathBuf, scope: Scope, local: bool, dropin: bool) -> Location {
    Location {
        path,
        scope,
        local,
        dropin,
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn matching_toml(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| is_toml(path))
        .collect()
}

fn is_toml(path: &Path) -> bool {
    let Some(name) = path.file_name() else {
        return false;
    };
    #[cfg(windows)]
    {
        name.to_string_lossy().to_lowercase().ends_with(".toml")
    }
    #[cfg(not(windows))]
    {
        name.as_encoded_bytes().ends_with(b".toml")
    }
}

fn compare_names(left: &str, right: &str) -> Ordering {
    #[cfg(windows)]
    {
        left.to_lowercase().cmp(&right.to_lowercase())
    }
    #[cfg(not(windows))]
    {
        left.cmp(right)
    }
}

fn name_eq(left: &str, right: &str) -> bool {
    #[cfg(windows)]
    {
        left.to_lowercase() == right.to_lowercase()
    }
    #[cfg(not(windows))]
    {
        left == right
    }
}

fn dedup(files: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut unique = Vec::with_capacity(files.len());
    for file in files {
        if seen.insert(normalize(&file)) {
            unique.push(file);
        }
    }
    unique
}

fn dedup_locations(locations: Vec<Location>) -> Vec<Location> {
    let mut seen = HashSet::new();
    let mut unique = Vec::with_capacity(locations.len());
    for location in locations {
        if seen.insert(normalize(&location.path)) {
            unique.push(location);
        }
    }
    unique
}

fn normalize(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        PathBuf::from(path.to_string_lossy().to_lowercase())
    }
    #[cfg(not(windows))]
    {
        path.to_path_buf()
    }
}

/// The XDG config home, when the environment names an absolute path.
fn xdg_config_home() -> Option<PathBuf> {
    xdg_config_home_from(std::env::var_os("XDG_CONFIG_HOME"))
}

/// The XDG config home of an environment value.
///
/// An empty or relative value is ignored, as the base directory
/// specification requires.
fn xdg_config_home_from(value: Option<std::ffi::OsString>) -> Option<PathBuf> {
    let value = value?;
    if value.is_empty() {
        return None;
    }
    let path = PathBuf::from(value);
    path.is_absolute().then_some(path)
}

fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Some(profile) = std::env::var_os("USERPROFILE") {
            return Some(PathBuf::from(profile));
        }
        let drive = std::env::var_os("HOMEDRIVE")?;
        let path = std::env::var_os("HOMEPATH")?;
        let mut home = PathBuf::from(drive);
        home.push(path);
        Some(home)
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("HOME").map(PathBuf::from)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::assert_is_empty)]
    use super::*;

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
        std::fs::write(path, "").expect("write file");
    }

    fn layout() -> Hierarchy {
        Hierarchy::new([".config/demo"], [".config/demo"]).with_project_files(["demo.toml"])
    }

    #[test]
    fn discovers_every_scope_closest_first() {
        let temp = tempfile::tempdir().expect("tempdir");
        let cwd = temp.path().join("project");
        let home = temp.path().join("home");
        let system = temp.path().join("etc/demo");
        let dot_local = cwd.join(".demo.local.toml");
        let local = cwd.join("demo.local.toml");
        let dot = cwd.join(".demo.toml");
        let shared = cwd.join("demo.toml");
        let main = cwd.join(".config/demo/config.toml");
        let conf_b = cwd.join(".config/demo/conf.d/b.toml");
        let conf_a = cwd.join(".config/demo/conf.d/a.toml");
        let user_main = home.join(".config/demo/config.toml");
        let user_conf = home.join(".config/demo/conf.d/x.toml");
        let system_main = system.join("config.toml");
        for path in [
            &dot_local,
            &local,
            &dot,
            &shared,
            &main,
            &conf_b,
            &conf_a,
            &user_main,
            &user_conf,
            &system_main,
        ] {
            touch(path);
        }
        let hierarchy = layout().with_system_dirs([system.clone()]);
        assert_eq!(
            hierarchy.discover_in(&cwd, &home),
            vec![
                dot_local,
                local,
                dot,
                shared,
                main,
                conf_b,
                conf_a,
                user_main,
                user_conf,
                system_main
            ]
        );
    }

    #[test]
    fn builds_the_default_application_layout() {
        // The XDG root is injected: the crate cannot set the environment, so
        // a test that read it would depend on the machine it runs on.
        let hierarchy = Hierarchy::for_app_with_xdg("myapp", None);
        assert_eq!(hierarchy.project_dirs, vec![PathBuf::from(".config/myapp")]);
        assert_eq!(hierarchy.user_dirs, vec![PathBuf::from(".config/myapp")]);
        assert_eq!(
            hierarchy.project_files,
            vec!["myapp.toml", ".config/myapp.toml"]
        );
        assert_eq!(hierarchy.system_dirs, vec![PathBuf::from("/etc/myapp")]);
        assert!(hierarchy.search_parents);

        let custom = Hierarchy::for_app_in_with_xdg("myapp", "/opt", None);
        assert_eq!(custom.system_dirs, vec![PathBuf::from("/opt/myapp")]);
    }

    #[test]
    fn the_default_layout_follows_the_xdg_config_home_of_the_process() {
        // The crate cannot set the environment, so the value of the variable
        // is whatever the machine has. What this test pins is the wiring:
        // the default layout takes the XDG root from the process. The value
        // itself is covered by the tests that inject the root.
        let hierarchy = Hierarchy::for_app("myapp");
        let expected = Hierarchy::for_app_with_xdg("myapp", xdg_config_home());
        assert_eq!(hierarchy.user_dirs, expected.user_dirs);
        assert_eq!(hierarchy.project_dirs, vec![PathBuf::from(".config/myapp")]);

        let custom = Hierarchy::for_app_in("myapp", "/opt");
        let expected = Hierarchy::for_app_in_with_xdg("myapp", "/opt", xdg_config_home());
        assert_eq!(custom.user_dirs, expected.user_dirs);
        assert_eq!(custom.system_dirs, vec![PathBuf::from("/opt/myapp")]);
    }

    #[test]
    fn parent_search_finds_ancestor_configs() {
        let temp = tempfile::tempdir().expect("tempdir");
        let cwd = temp.path().join("repo/nested");
        let home = temp.path().join("home");
        let parent = temp.path().join("repo/.config/demo/config.toml");
        let child = cwd.join(".config/demo/config.toml");
        touch(&parent);
        touch(&child);
        assert_eq!(
            layout().with_parent_search(true).discover_in(&cwd, &home),
            vec![child, parent]
        );
    }

    #[test]
    fn searches_every_project_directory_in_order() {
        let temp = tempfile::tempdir().expect("tempdir");
        let cwd = temp.path().join("project");
        let home = temp.path().join("home");
        let named = cwd.join("demo.toml");
        let canonical = cwd.join(".config/demo/config.toml");
        let legacy = cwd.join(".legacy/demo/config.toml");
        for path in [&named, &canonical, &legacy] {
            touch(path);
        }
        let hierarchy = Hierarchy::new(
            [".config/demo", ".legacy/demo"],
            std::iter::empty::<PathBuf>(),
        )
        .with_project_files(["demo.toml"]);
        assert_eq!(
            hierarchy.discover_in(&cwd, &home),
            vec![named, canonical, legacy]
        );
    }

    #[test]
    fn parent_search_covers_every_project_directory() {
        let temp = tempfile::tempdir().expect("tempdir");
        let cwd = temp.path().join("repo/nested");
        let home = temp.path().join("home");
        let parent_canonical = temp.path().join("repo/.config/demo/config.toml");
        let parent_legacy = temp.path().join("repo/.legacy/demo/config.toml");
        let child_legacy = cwd.join(".legacy/demo/config.toml");
        for path in [&parent_canonical, &parent_legacy, &child_legacy] {
            touch(path);
        }
        let hierarchy = Hierarchy::new(
            [".config/demo", ".legacy/demo"],
            std::iter::empty::<PathBuf>(),
        )
        .with_parent_search(true);
        assert_eq!(
            hierarchy.discover_in(&cwd, &home),
            vec![child_legacy, parent_canonical, parent_legacy]
        );
    }

    #[test]
    fn builders_replace_scope_directories() {
        let hierarchy = Hierarchy::new([".config/demo"], [".config/demo"])
            .with_project_dirs([".legacy/demo"])
            .with_user_dirs([".demo"]);
        assert_eq!(hierarchy.project_dirs, vec![PathBuf::from(".legacy/demo")]);
        assert_eq!(hierarchy.user_dirs, vec![PathBuf::from(".demo")]);
    }

    #[test]
    fn drop_in_fragments_load_last_alphabetically_first() {
        let temp = tempfile::tempdir().expect("tempdir");
        let cwd = temp.path().join("project");
        let home = temp.path().join("home");
        let dropins = cwd.join(".config/demo/conf.d");
        let early = dropins.join("10-a.toml");
        let late = dropins.join("20-b.toml");
        let late_local = dropins.join("20-b.local.toml");
        let late_dot = dropins.join(".20-b.toml");
        let late_dot_local = dropins.join(".20-b.local.toml");
        for path in [&early, &late, &late_local, &late_dot, &late_dot_local] {
            touch(path);
        }
        touch(&dropins.join("notes.txt"));
        touch(&dropins.join(".toml"));
        touch(&dropins.join("broken.toml.bak"));
        assert_eq!(
            layout().discover_in(&cwd, &home),
            vec![
                late_dot_local.clone(),
                late_local.clone(),
                late_dot.clone(),
                late.clone(),
                early.clone()
            ]
        );
        let locations = layout().locations_in(&cwd, &home);
        let dropins: Vec<PathBuf> = locations
            .iter()
            .filter(|location| location.dropin)
            .map(|location| location.path.clone())
            .collect();
        assert_eq!(
            dropins,
            vec![late_dot_local, late_local, late_dot, late, early]
        );
        assert!(
            locations
                .iter()
                .filter(|location| location.dropin)
                .all(|location| location.local
                    == location.path.file_name().is_some_and(|name| {
                        let name = name.to_string_lossy();
                        name.starts_with('.') || name.ends_with(".local.toml")
                    }))
        );
    }

    #[test]
    fn locations_report_scope_and_kind_for_missing_files() {
        let temp = tempfile::tempdir().expect("tempdir");
        let cwd = temp.path().join("project");
        let home = temp.path().join("home");
        let system = temp.path().join("etc/demo");
        let main = cwd.join(".config/demo/config.toml");
        touch(&main);
        let locations = layout()
            .with_system_dirs([system.clone()])
            .locations_in(&cwd, &home);
        assert_eq!(locations.len(), 16);
        assert_eq!(locations[0].path, cwd.join(".demo.local.toml"));
        assert!(locations[0].local);
        assert_eq!(locations[0].scope, Scope::Project);
        assert!(!locations[0].dropin);
        assert_eq!(locations[1].path, cwd.join("demo.local.toml"));
        assert_eq!(locations[2].path, cwd.join(".demo.toml"));
        assert_eq!(locations[3].path, cwd.join("demo.toml"));
        assert!(!locations[3].local);
        assert_eq!(locations[7].path, main);
        assert_eq!(
            locations[8].path,
            home.join(".config/demo/.config.local.toml")
        );
        assert_eq!(locations[11].path, home.join(".config/demo/config.toml"));
        assert_eq!(locations[11].scope, Scope::User);
        assert_eq!(locations[15].path, system.join("config.toml"));
        assert_eq!(locations[15].scope, Scope::System);
        assert!(locations.iter().all(|location| !location.dropin));
        assert_eq!(Scope::Project.as_str(), "project");
        assert_eq!(Scope::User.as_str(), "user");
        assert_eq!(Scope::System.as_str(), "system");
    }

    #[test]
    fn deduplicates_locations_and_keeps_the_closest_scope() {
        let temp = tempfile::tempdir().expect("tempdir");
        let root = temp.path();
        let hierarchy = Hierarchy::new([".config/demo"], [".config/demo"])
            .with_project_files(["demo.toml", "demo.toml"]);
        let locations = hierarchy.locations_in(root, root);
        assert_eq!(locations.len(), 8);
        assert_eq!(locations[0].path, root.join(".demo.local.toml"));
        assert_eq!(locations[1].path, root.join("demo.local.toml"));
        assert_eq!(locations[2].path, root.join(".demo.toml"));
        assert_eq!(locations[3].path, root.join("demo.toml"));
        assert_eq!(locations[7].path, root.join(".config/demo/config.toml"));
        assert!(
            locations
                .iter()
                .all(|location| location.scope == Scope::Project)
        );
    }

    #[test]
    fn names_the_file_a_write_belongs_in() {
        let temp = tempfile::tempdir().expect("tempdir");
        let cwd = temp.path().join("project");
        let home = temp.path().join("home");
        let system = temp.path().join("etc/demo");
        let hierarchy = layout().with_system_dirs([system.clone()]);
        assert_eq!(
            hierarchy.writable_location(Scope::Project, &cwd, &home),
            Some(cwd.join(".config/demo/config.toml"))
        );
        assert_eq!(
            hierarchy.writable_location(Scope::User, &cwd, &home),
            Some(home.join(".config/demo/config.toml"))
        );
        assert_eq!(
            hierarchy.writable_location(Scope::System, &cwd, &home),
            Some(system.join("config.toml"))
        );
        assert_eq!(layout().writable_location(Scope::System, &cwd, &home), None);

        let multi = layout().with_project_dirs([".config/demo", ".legacy/demo"]);
        assert_eq!(
            multi.writable_location(Scope::Project, &cwd, &home),
            Some(cwd.join(".config/demo/config.toml"))
        );

        let custom = Hierarchy {
            entry: "main.toml".to_owned(),
            ..layout()
        };
        assert_eq!(
            custom.writable_location(Scope::User, &cwd, &home),
            Some(home.join(".config/demo/main.toml"))
        );
    }

    #[test]
    fn groups_the_variants_of_every_project_file() {
        let temp = tempfile::tempdir().expect("tempdir");
        let cwd = temp.path().join("project");
        let home = temp.path().join("home");
        let hierarchy = Hierarchy::new([".config/demo"], [".config/demo"])
            .with_project_files(["extra.toml", "myapp.toml"]);
        let locations = hierarchy.locations_in(&cwd, &home);
        let paths: Vec<PathBuf> = locations
            .iter()
            .map(|location| location.path.clone())
            .collect();
        assert_eq!(
            paths[..8].to_vec(),
            vec![
                cwd.join(".extra.local.toml"),
                cwd.join("extra.local.toml"),
                cwd.join(".extra.toml"),
                cwd.join("extra.toml"),
                cwd.join(".myapp.local.toml"),
                cwd.join("myapp.local.toml"),
                cwd.join(".myapp.toml"),
                cwd.join("myapp.toml"),
            ]
        );
    }

    #[test]
    fn honours_the_xdg_config_home() {
        let xdg = PathBuf::from("/xdg");
        let hierarchy = Hierarchy::for_app_with_xdg("myapp", Some(xdg.clone()));
        assert_eq!(hierarchy.user_dirs, vec![xdg.join("myapp")]);
        assert_eq!(hierarchy.project_dirs, vec![PathBuf::from(".config/myapp")]);
        assert_eq!(hierarchy.system_dirs, vec![PathBuf::from("/etc/myapp")]);
        assert!(hierarchy.search_parents);

        let plain = Hierarchy::for_app_with_xdg("myapp", None);
        assert_eq!(plain.user_dirs, vec![PathBuf::from(".config/myapp")]);

        let custom = Hierarchy::for_app_in_with_xdg("myapp", "/opt", Some(xdg.clone()));
        assert_eq!(custom.system_dirs, vec![PathBuf::from("/opt/myapp")]);
        assert_eq!(custom.user_dirs, vec![xdg.join("myapp")]);
    }

    #[test]
    fn an_absolute_user_directory_replaces_the_home_directory() {
        let temp = tempfile::tempdir().expect("tempdir");
        let home = temp.path().join("home");
        let config = temp.path().join("xdg/demo/config.toml");
        touch(&config);
        let hierarchy = Hierarchy::new([".config/demo"], [temp.path().join("xdg/demo")]);
        assert_eq!(
            hierarchy.discover_in(&temp.path().join("project"), &home),
            vec![config]
        );
    }

    #[test]
    fn ignores_an_empty_or_relative_xdg_config_home() {
        assert_eq!(xdg_config_home_from(None), None);
        assert_eq!(xdg_config_home_from(Some(std::ffi::OsString::new())), None);
        assert_eq!(
            xdg_config_home_from(Some(std::ffi::OsString::from("relative"))),
            None
        );
        let absolute = std::env::temp_dir();
        assert_eq!(
            xdg_config_home_from(Some(absolute.clone().into_os_string())),
            Some(absolute)
        );
    }

    #[test]
    fn drops_the_machine_wide_scope() {
        let temp = tempfile::tempdir().expect("tempdir");
        let cwd = temp.path().join("project");
        let home = temp.path().join("home");
        let project = cwd.join(".config/demo/config.toml");
        let machine = temp.path().join("etc/demo/config.toml");
        touch(&project);
        touch(&machine);
        let hierarchy = Hierarchy::for_app("demo")
            .with_parent_search(false)
            .without_system_dir();
        assert!(hierarchy.system_dirs.is_empty());
        assert_eq!(hierarchy.discover_in(&cwd, &home), vec![project]);
    }

    #[test]
    fn ignores_missing_files_and_non_toml_dropins() {
        let temp = tempfile::tempdir().expect("tempdir");
        let cwd = temp.path().join("project");
        let home = temp.path().join("home");
        let dropin = cwd.join(".config/demo/conf.d/10-a.toml");
        touch(&dropin);
        touch(&cwd.join(".config/demo/conf.d/notes.txt"));
        assert_eq!(layout().discover_in(&cwd, &home), vec![dropin]);
        assert!(layout().discover_in(&home.join("absent"), &home).is_empty());
    }

    #[test]
    fn expands_files_directories_and_deduplicates() {
        let temp = tempfile::tempdir().expect("tempdir");
        let dir = temp.path();
        let main = dir.join("config.toml");
        let main_local = dir.join("config.local.toml");
        let main_dot = dir.join(".config.toml");
        let extra = dir.join("extra.toml");
        let hidden = dir.join(".hidden.toml");
        let nested = dir.join("conf.d/10-more.toml");
        let nested_last = dir.join("conf.d/20-last.toml");
        for path in [
            &main,
            &main_local,
            &main_dot,
            &extra,
            &hidden,
            &nested,
            &nested_last,
        ] {
            touch(path);
        }
        assert_eq!(
            layout().expand(&[dir.to_path_buf()]).expect("expand"),
            vec![
                main_local,
                main_dot,
                main.clone(),
                hidden,
                extra,
                nested_last,
                nested
            ]
        );
        let entries = vec![main.clone(), main.clone()];
        assert_eq!(
            layout().expand(&entries).expect("expand"),
            vec![main.clone()]
        );
        assert_eq!(
            layout()
                .expand(std::slice::from_ref(&main))
                .expect("expand"),
            vec![main]
        );
        assert!(matches!(
            layout().expand(&[dir.join("absent")]),
            Err(Error::MissingPath(_))
        ));
    }

    #[test]
    fn discovers_from_process_environment() {
        // The test process always has a working directory and, on CI, a home.
        // The exact files are irrelevant; this covers the default path lookup.
        let _ = layout().discover().expect("discover");
    }

    #[test]
    fn handles_unreadable_directories_and_nameless_paths() {
        let temp = tempfile::tempdir().expect("tempdir");
        assert!(matching_toml(&temp.path().join("absent")).is_empty());
        assert!(!is_toml(Path::new("")));
        assert_eq!(file_name(Path::new("")), "");
    }

    #[test]
    fn expands_directory_without_entry() {
        let temp = tempfile::tempdir().expect("tempdir");
        let extra = temp.path().join("extra.toml");
        touch(&extra);
        assert_eq!(
            layout()
                .expand(&[temp.path().to_path_buf()])
                .expect("expand"),
            vec![extra]
        );
    }

    #[test]
    fn classifies_local_notations() {
        assert_eq!(
            local_variants("myapp.toml"),
            vec![".myapp.local.toml", "myapp.local.toml", ".myapp.toml"]
        );
        assert!(local_variants("myapp").is_empty());
        assert!(local_variants(".toml").is_empty());
        assert!(local_variants(".myapp.toml").is_empty());
        assert!(local_variants("myapp.local.toml").is_empty());
        assert!(local_variants("MyApp.LOCAL.toml").is_empty());
        assert_eq!(classify("myapp.toml"), Some(("myapp".to_owned(), 0)));
        assert_eq!(classify("myapp.local.toml"), Some(("myapp".to_owned(), 2)));
        assert_eq!(classify("MyApp.LOCAL.toml"), Some(("MyApp".to_owned(), 2)));
        assert_eq!(classify(".myapp.local.toml"), Some(("myapp".to_owned(), 3)));
        assert_eq!(classify("a.b.toml"), Some(("a.b".to_owned(), 0)));
        assert_eq!(classify(".myapp.toml"), Some(("myapp".to_owned(), 1)));
        assert_eq!(classify("myapp.TOML"), Some(("myapp".to_owned(), 0)));
        assert_eq!(classify(".local.toml"), Some(("local".to_owned(), 1)));
        assert_eq!(classify("..toml"), None);
        assert_eq!(classify(".toml"), None);
        assert_eq!(classify("myapp.txt"), None);
        assert_eq!(toml_stem("myapp.txt"), None);
        assert_eq!(toml_stem(".toml"), None);
    }
}
