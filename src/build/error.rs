use std::fmt;
use std::path::PathBuf;

use crate::error::PackError;
use crate::providers::PathError;

/// Failures from [`crate::build`] and [`crate::update`].
#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    #[error("environment variable `{name}` is not set ({source})")]
    Env {
        name: &'static str,
        #[source]
        source: std::env::VarError,
    },
    #[error("failed to read {}: {source}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to write {}: {source}", path.display())]
    Write {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse {}: {source}", path.display())]
    Config {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("unknown icon source `{name}`. Known sources: {known}")]
    UnknownProvider { name: String, known: String },
    #[error(transparent)]
    Path(#[from] PathError),
    #[error("unsafe relative path `{0}`")]
    UnsafePath(String),
    #[error("{0}")]
    Missing(MissingList),
    #[error("cached file {} is not a usable SVG ({reason})", path.display())]
    InvalidSvg { path: PathBuf, reason: String },
    #[error(transparent)]
    Pack(#[from] PackError),
    #[error("could not download `{icon}` ({key}) from {provider}: {detail}")]
    Download {
        key: String,
        icon: String,
        provider: String,
        detail: String,
    },
    #[error("HTTP {status} for {url}")]
    HttpStatus { url: String, status: u16 },
    #[error("request to {url} failed: {message}")]
    Http { url: String, message: String },
    #[error("icon cache metadata {} is invalid: {message}", path.display())]
    CacheMeta { path: PathBuf, message: String },
    #[error("failed to encode the icon pack: {0}")]
    Encode(String),
    #[error("failed to generate the JSON schema: {0}")]
    Schema(String),
    #[error(
        "export directory `{directory}` must stay inside the project and must not contain `..`"
    )]
    ExportPath { directory: String },
    #[error("custom element name `{name}` must be lowercase and contain a hyphen")]
    ElementName { name: String },
    #[error("component color `{color}` must be `stroke`, `fill`, or `none`")]
    ComponentColor { color: String },
}

impl BuildError {
    pub(crate) fn read(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Read {
            path: path.into(),
            source,
        }
    }

    pub(crate) fn write(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Write {
            path: path.into(),
            source,
        }
    }
}

/// Icons referenced by the config that are not in the local cache.
#[derive(Debug)]
pub struct MissingList {
    pub cache_dir: PathBuf,
    pub missing: Vec<MissingIcon>,
}

/// One config entry the cache could not satisfy.
#[derive(Debug)]
pub struct MissingIcon {
    pub key: String,
    pub provider: String,
    pub tried: Vec<String>,
}

impl fmt::Display for MissingList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "icons are missing from the local cache at {}.",
            self.cache_dir.display()
        )?;
        writeln!(
            f,
            "Builds never download icons and never call the GitHub API. Run `uiicons-update` (or `uiicons::update()`) while online, then rebuild:"
        )?;
        for icon in &self.missing {
            writeln!(
                f,
                "  - `{}` from {} (tried {})",
                icon.key,
                icon.provider,
                icon.tried.join(", ")
            )?;
        }
        Ok(())
    }
}

/// Counts from one explicit update.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateReport {
    /// SVG files written to the cache.
    pub downloaded: usize,
    /// SVG files left untouched because the cached copy was still current.
    pub unchanged: usize,
    /// Alias names discovered from provider metadata.
    pub aliases_discovered: usize,
}
