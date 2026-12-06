//! Error type shared by discovery and loading.

use std::fmt;
use std::io;
use std::path::PathBuf;

/// A configuration hierarchy error.
///
/// Every variant carries the path it came from, so callers can report the
/// failing file without reconstructing context.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// An explicit path passed to [`crate::Hierarchy::expand`] does not exist.
    MissingPath(PathBuf),
    /// A file could not be read.
    Read {
        /// Path that could not be read.
        path: PathBuf,
        /// Underlying I/O error.
        source: io::Error,
    },
    /// A file could not be parsed as TOML.
    Parse {
        /// Path that could not be parsed.
        path: PathBuf,
        /// Underlying TOML error.
        source: toml::de::Error,
    },
    /// A file has a format the library does not support.
    UnsupportedFormat {
        /// Path of the file.
        path: PathBuf,
        /// The extension that was found, including the dot.
        extension: String,
    },
    /// A placeholder refers to a variable that is not set.
    UnresolvedVariable {
        /// File that used the variable.
        path: PathBuf,
        /// Name of the variable.
        name: String,
    },
    /// A section expected to be a table has another type.
    SectionNotTable {
        /// File containing the section.
        path: PathBuf,
        /// Section name.
        key: String,
    },
    /// A named table inside a section has another type.
    EntryNotTable {
        /// File containing the entry.
        path: PathBuf,
        /// Section name.
        key: String,
        /// Entry name.
        name: String,
    },
    /// The current working directory could not be determined.
    CurrentDir(io::Error),
    /// Neither `HOME` nor the Windows profile variables were set.
    NoHomeDir,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingPath(path) => {
                write!(f, "config path does not exist: {}", path.display())
            }
            Self::Read { path, source } => {
                write!(f, "cannot read {}: {source}", path.display())
            }
            Self::Parse { path, source } => write!(f, "{}: {source}", path.display()),
            Self::UnsupportedFormat { path, extension } => {
                write!(
                    f,
                    "{}: unsupported config format '{extension}'; only TOML is supported",
                    path.display()
                )
            }
            Self::UnresolvedVariable { path, name } => {
                write!(f, "{}: {name} is not set", path.display())
            }
            Self::SectionNotTable { path, key } => {
                write!(f, "{}: [{key}] must be a table", path.display())
            }
            Self::EntryNotTable { path, key, name } => {
                write!(f, "{}: {key}.{name} must be a table", path.display())
            }
            Self::CurrentDir(source) => {
                write!(f, "cannot determine current directory: {source}")
            }
            Self::NoHomeDir => f.write_str("cannot determine home directory"),
        }
    }
}

impl std::error::Error for Error {
    #[allow(clippy::match_same_arms)] // The arms return different source types.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read { source, .. } => Some(source),
            Self::Parse { source, .. } => Some(source),
            Self::CurrentDir(source) => Some(source),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    #[test]
    fn displays_errors_without_underlying_causes() {
        assert_eq!(
            Error::MissingPath(PathBuf::from("missing")).to_string(),
            "config path does not exist: missing"
        );
        assert_eq!(
            Error::CurrentDir(io::Error::other("boom")).to_string(),
            "cannot determine current directory: boom"
        );
        assert_eq!(
            Error::NoHomeDir.to_string(),
            "cannot determine home directory"
        );
        assert_eq!(
            Error::UnsupportedFormat {
                path: PathBuf::from("c.yaml"),
                extension: ".yaml".to_owned(),
            }
            .to_string(),
            "c.yaml: unsupported config format '.yaml'; only TOML is supported"
        );
    }

    #[test]
    fn source_returns_the_underlying_error() {
        let read = Error::Read {
            path: PathBuf::from("a.toml"),
            source: io::Error::other("boom"),
        };
        assert!(std::error::Error::source(&read).is_some());

        let parse = "not valid"
            .parse::<toml::Table>()
            .expect_err("invalid TOML");
        let parse = Error::Parse {
            path: PathBuf::from("a.toml"),
            source: parse,
        };
        assert!(std::error::Error::source(&parse).is_some());

        let current = Error::CurrentDir(io::Error::other("boom"));
        assert!(std::error::Error::source(&current).is_some());

        assert!(std::error::Error::source(&Error::NoHomeDir).is_none());
    }
}
