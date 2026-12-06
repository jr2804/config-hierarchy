//! Python bindings for the `config-hierarchy-rs` core.
//!
//! The Python package keeps its dataclasses as the public API. This module
//! only performs discovery, parsing, and the generic table merge; it returns
//! plain tuples that the thin Python wrapper turns back into dataclasses.

#![allow(clippy::needless_pass_by_value, clippy::used_underscore_items)]

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;

use config_hierarchy::{
    ConfigFile, Hierarchy, MergedConfig, Scope, Setting, TableAccess, expand as expand_core,
    load as load_core, resolve_paths_with as resolve_paths_core,
};
use pyo3::create_exception;
use pyo3::exceptions::PyException;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};

create_exception!(_native, NativeError, PyException);
// A placeholder refers to a variable that is not set. It carries the name of
// the variable and the file that used it, so a caller can report both without
// parsing the message.
create_exception!(_native, NativeUnresolvedVariable, NativeError);
// A file has a format the library does not support. It carries the extension
// that was found and the file.
create_exception!(_native, NativeUnsupportedFormat, NativeError);

/// `Py<PyAny>` lost its `Clone` impl in `PyO3` 0.30; acquire the GIL explicitly
/// when the merge algorithm clones a value.
#[derive(Debug)]
struct PyValue(Py<PyAny>);

impl Clone for PyValue {
    fn clone(&self) -> Self {
        Python::attach(|py| Self(self.0.clone_ref(py)))
    }
}

impl PyValue {
    fn new(value: Bound<'_, PyAny>) -> Self {
        Self(value.unbind())
    }

    fn into_inner(self) -> Py<PyAny> {
        self.0
    }
}

type TableEntries = Vec<(String, Py<PyAny>, PathBuf)>;
type DuplicateEntries = Vec<(String, (Py<PyAny>, PathBuf), (Py<PyAny>, PathBuf))>;
type SingleEntryResult = (Option<(Py<PyAny>, PathBuf)>, Vec<(Py<PyAny>, PathBuf)>);
type OverlaySettings = Vec<(String, Py<PyAny>, PathBuf, Vec<(Py<PyAny>, PathBuf)>)>;

struct PyAccess<'py> {
    py: Python<'py>,
}

impl TableAccess for PyAccess<'_> {
    type Table = PyValue;
    type Value = PyValue;

    fn empty_table(&self) -> Self::Table {
        PyValue::new(PyDict::new(self.py).into_any())
    }

    fn get(&self, table: &Self::Table, key: &str) -> Option<Self::Value> {
        let table = table.0.bind(self.py);
        if table.contains(key).ok()? {
            table.get_item(key).ok().map(PyValue::new)
        } else {
            None
        }
    }

    fn as_table(&self, value: &Self::Value) -> Option<Self::Table> {
        value
            .0
            .bind(self.py)
            .cast::<PyDict>()
            .ok()
            .map(|table| PyValue::new(table.as_any().clone()))
    }

    fn entries(&self, table: &Self::Table) -> Vec<(String, Self::Value)> {
        let Ok(items) = table.0.bind(self.py).call_method0("items") else {
            return Vec::new();
        };
        let Ok(iterator) = items.try_iter() else {
            return Vec::new();
        };
        iterator
            .filter_map(Result::ok)
            .filter_map(|item| {
                let item = item.cast::<PyTuple>().ok()?;
                let name = item.get_item(0).ok()?.extract::<String>().ok()?;
                let value = item.get_item(1).ok()?;
                Some((name, PyValue::new(value)))
            })
            .collect()
    }

    fn insert(&self, table: &mut Self::Table, key: String, value: Self::Value) {
        let _ = table.0.bind(self.py).set_item(key, value.0);
    }

    fn table_into_value(&self, table: Self::Table) -> Self::Value {
        table
    }

    fn as_str(&self, value: &Self::Value) -> Option<String> {
        value
            .0
            .bind(self.py)
            .cast::<PyString>()
            .ok()
            .and_then(|text| text.to_str().ok().map(ToOwned::to_owned))
    }
}

/// Turn a core error into the Python exception that carries its details.
///
/// The errors a caller has to branch on get their own type and their
/// attributes; the rest keep the generic one.
fn native_error(error: config_hierarchy::Error) -> PyErr {
    match error {
        config_hierarchy::Error::UnresolvedVariable { path, name } => {
            let message = format!("{}: {name} is not set", path.display());
            let file = path.to_string_lossy().to_string();
            let error = NativeUnresolvedVariable::new_err(message);
            Python::attach(|py| {
                let value = error.value(py);
                value.setattr("variable", name).ok();
                value.setattr("path", &file).ok();
            });
            error
        }
        config_hierarchy::Error::UnsupportedFormat { path, extension } => {
            let message = format!(
                "{}: unsupported config format '{extension}'; only TOML is supported",
                path.display()
            );
            let file = path.to_string_lossy().to_string();
            let error = NativeUnsupportedFormat::new_err(message);
            Python::attach(|py| {
                let value = error.value(py);
                value.setattr("extension", extension).ok();
                value.setattr("path", &file).ok();
            });
            error
        }
        other => NativeError::new_err(other.to_string()),
    }
}

#[pyfunction]
#[pyo3(signature = (project_dirs, user_dirs, system_dirs, project_files, entry, dropins, search_parents, cwd, home))]
#[allow(clippy::too_many_arguments)]
fn discover(
    project_dirs: Vec<PathBuf>,
    user_dirs: Vec<PathBuf>,
    system_dirs: Vec<PathBuf>,
    project_files: Vec<String>,
    entry: String,
    dropins: String,
    search_parents: bool,
    cwd: PathBuf,
    home: PathBuf,
) -> Vec<PathBuf> {
    hierarchy(
        project_dirs,
        user_dirs,
        system_dirs,
        project_files,
        entry,
        dropins,
        search_parents,
    )
    .discover_in(&cwd, &home)
}

/// Every candidate location, closest first, as `(path, scope, local, dropin)`.
#[pyfunction]
#[pyo3(signature = (project_dirs, user_dirs, system_dirs, project_files, entry, dropins, search_parents, cwd, home))]
#[allow(clippy::too_many_arguments)]
fn locations(
    project_dirs: Vec<PathBuf>,
    user_dirs: Vec<PathBuf>,
    system_dirs: Vec<PathBuf>,
    project_files: Vec<String>,
    entry: String,
    dropins: String,
    search_parents: bool,
    cwd: PathBuf,
    home: PathBuf,
) -> Vec<(PathBuf, String, bool, bool)> {
    hierarchy(
        project_dirs,
        user_dirs,
        system_dirs,
        project_files,
        entry,
        dropins,
        search_parents,
    )
    .locations_in(&cwd, &home)
    .into_iter()
    .map(|location| {
        (
            location.path,
            location.scope.as_str().to_owned(),
            location.local,
            location.dropin,
        )
    })
    .collect()
}

#[pyfunction]
#[pyo3(signature = (project_dirs, user_dirs, system_dirs, project_files, entry, dropins, search_parents, cwd, home, scope))]
#[allow(clippy::too_many_arguments)]
fn writable_location(
    project_dirs: Vec<PathBuf>,
    user_dirs: Vec<PathBuf>,
    system_dirs: Vec<PathBuf>,
    project_files: Vec<String>,
    entry: String,
    dropins: String,
    search_parents: bool,
    cwd: PathBuf,
    home: PathBuf,
    scope: &str,
) -> Option<PathBuf> {
    let scope = match scope {
        "project" => Scope::Project,
        "user" => Scope::User,
        "system" => Scope::System,
        _ => return None,
    };
    hierarchy(
        project_dirs,
        user_dirs,
        system_dirs,
        project_files,
        entry,
        dropins,
        search_parents,
    )
    .writable_location(scope, &cwd, &home)
}

fn hierarchy(
    project_dirs: Vec<PathBuf>,
    user_dirs: Vec<PathBuf>,
    system_dirs: Vec<PathBuf>,
    project_files: Vec<String>,
    entry: String,
    dropins: String,
    search_parents: bool,
) -> Hierarchy {
    Hierarchy {
        project_dirs,
        user_dirs,
        system_dirs,
        project_files,
        entry,
        dropins,
        search_parents,
    }
}

#[pyfunction]
fn expand(entry: String, dropins: String, entries: Vec<PathBuf>) -> PyResult<Vec<PathBuf>> {
    expand_core(&entry, &dropins, &entries).map_err(native_error)
}

#[pyfunction]
#[pyo3(signature = (paths, interpolate=false, env=None, strict=true))]
fn load(
    py: Python<'_>,
    paths: Vec<PathBuf>,
    interpolate: bool,
    env: Option<HashMap<String, String>>,
    strict: bool,
) -> PyResult<Vec<(PathBuf, Py<PyDict>)>> {
    let mut merged = load_core(&paths).map_err(native_error)?;
    if interpolate {
        let values = env.unwrap_or_default();
        config_hierarchy::interpolate_with(
            &mut merged.files,
            &|name| values.get(name).cloned(),
            strict,
        )
        .map_err(native_error)?;
    }
    merged
        .files
        .into_iter()
        .map(|file| {
            let table = PyDict::new(py);
            for (key, value) in &file.data {
                table.set_item(key, toml_to_py(py, value)?.into_inner())?;
            }
            Ok((file.path, table.unbind()))
        })
        .collect()
}

#[pyfunction]
fn tables(
    py: Python<'_>,
    files: Vec<(PathBuf, Py<PyAny>)>,
    key: String,
) -> PyResult<(TableEntries, DuplicateEntries)> {
    let merged = MergedConfig {
        files: files
            .into_iter()
            .map(|(path, data)| ConfigFile {
                path,
                data: PyValue(data),
            })
            .collect(),
    };
    let access = PyAccess { py };
    let result = merged.tables_with(&access, &key).map_err(native_error)?;
    let entries = result
        .tables
        .into_iter()
        .map(|(name, entry)| (name, entry.body.into_inner(), entry.path))
        .collect();
    let duplicates = result
        .duplicates
        .into_iter()
        .map(|duplicate| {
            (
                duplicate.name,
                (duplicate.kept.body.into_inner(), duplicate.kept.path),
                (duplicate.dropped.body.into_inner(), duplicate.dropped.path),
            )
        })
        .collect();
    Ok((entries, duplicates))
}

#[pyfunction]
fn single(
    py: Python<'_>,
    files: Vec<(PathBuf, Py<PyAny>)>,
    key: String,
) -> PyResult<SingleEntryResult> {
    let merged = MergedConfig {
        files: files
            .into_iter()
            .map(|(path, data)| ConfigFile {
                path,
                data: PyValue(data),
            })
            .collect(),
    };
    let access = PyAccess { py };
    let result = merged.single_with(&access, &key).map_err(native_error)?;
    let selected = result
        .selected
        .map(|entry| (entry.body.into_inner(), entry.path));
    let overridden = result
        .overridden
        .into_iter()
        .map(|entry| (entry.body.into_inner(), entry.path))
        .collect();
    Ok((selected, overridden))
}

#[pyfunction]
fn overlay(py: Python<'_>, files: Vec<(PathBuf, Py<PyAny>)>) -> (Py<PyAny>, OverlaySettings) {
    let merged = MergedConfig {
        files: files
            .into_iter()
            .map(|(path, data)| ConfigFile {
                path,
                data: PyValue(data),
            })
            .collect(),
    };
    let access = PyAccess { py };
    let result = merged.overlay_with(&access);
    let settings = result
        .settings
        .into_iter()
        .map(|setting| {
            (
                setting.key,
                setting.value.into_inner(),
                setting.path,
                setting
                    .overridden
                    .into_iter()
                    .map(|entry| (entry.value.into_inner(), entry.path))
                    .collect(),
            )
        })
        .collect();
    (result.table.into_inner(), settings)
}

fn toml_to_py(py: Python<'_>, value: &toml::Value) -> PyResult<PyValue> {
    match value {
        toml::Value::String(text) => Ok(PyValue::new(PyString::new(py, text).into_any())),
        toml::Value::Integer(number) => Ok(PyValue::new(PyInt::new(py, *number).into_any())),
        toml::Value::Float(number) => Ok(PyValue::new(PyFloat::new(py, *number).into_any())),
        toml::Value::Boolean(boolean) => Ok(PyValue::new(
            PyBool::new(py, *boolean).to_owned().into_any(),
        )),
        toml::Value::Datetime(datetime) => {
            let name = match (datetime.date.is_some(), datetime.time.is_some()) {
                (true, true) => "datetime",
                (true, false) => "date",
                (false, true) => "time",
                (false, false) => unreachable!("TOML datetime always has a date or a time"),
            };
            let class = py.import("datetime")?.getattr(name)?;
            Ok(PyValue::new(
                class
                    .call_method1("fromisoformat", (datetime.to_string(),))?
                    .into_any(),
            ))
        }
        toml::Value::Array(array) => {
            let list = PyList::empty(py);
            for item in array {
                list.append(toml_to_py(py, item)?.into_inner())?;
            }
            Ok(PyValue::new(list.into_any()))
        }
        toml::Value::Table(table) => {
            let dict = PyDict::new(py);
            for (key, item) in table {
                dict.set_item(key, toml_to_py(py, item)?.into_inner())?;
            }
            Ok(PyValue::new(dict.into_any()))
        }
    }
}

#[pyfunction]
fn resolve_paths(
    py: Python<'_>,
    settings: Vec<(String, Py<PyAny>, PathBuf)>,
    keys: Vec<String>,
) -> Vec<(String, String, Option<String>, bool)> {
    let access = PyAccess { py };
    let wanted: BTreeSet<String> = keys.into_iter().collect();
    let settings: Vec<Setting<PyValue>> = settings
        .into_iter()
        .map(|(key, value, path)| Setting {
            key,
            value: PyValue(value),
            path,
            overridden: Vec::new(),
        })
        .collect();
    resolve_paths_core(&access, &settings, &wanted)
        .into_iter()
        .map(|entry| {
            (
                entry.key,
                entry.value.to_string_lossy().into_owned(),
                entry.path.map(|path| path.to_string_lossy().into_owned()),
                entry.resolved,
            )
        })
        .collect()
}

#[pymodule]
fn _native(module: &Bound<'_, PyModule>) -> PyResult<()> {
    module.add("NativeError", module.py().get_type::<NativeError>())?;
    module.add(
        "NativeUnresolvedVariable",
        module.py().get_type::<NativeUnresolvedVariable>(),
    )?;
    module.add(
        "NativeUnsupportedFormat",
        module.py().get_type::<NativeUnsupportedFormat>(),
    )?;
    module.add_function(wrap_pyfunction!(discover, module)?)?;
    module.add_function(wrap_pyfunction!(locations, module)?)?;
    module.add_function(wrap_pyfunction!(expand, module)?)?;
    module.add_function(wrap_pyfunction!(load, module)?)?;
    module.add_function(wrap_pyfunction!(tables, module)?)?;
    module.add_function(wrap_pyfunction!(single, module)?)?;
    module.add_function(wrap_pyfunction!(overlay, module)?)?;
    module.add_function(wrap_pyfunction!(resolve_paths, module)?)?;
    module.add_function(wrap_pyfunction!(writable_location, module)?)?;
    Ok(())
}
