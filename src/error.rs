//! Error types for packing, lookup, decoding, and (with the `build` feature) building.

use std::path::PathBuf;

/// Errors returned by packing, decoding, and build/update entry points.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to access {}: {source}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error(transparent)]
    Pack(#[from] PackError),
    #[error("embedded icon pack is invalid: {0}")]
    Decode(String),
    #[cfg(feature = "build")]
    #[error(transparent)]
    Build(#[from] crate::build::BuildError),
}

/// Failure while inserting icons into a pack.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PackError {
    #[error("icon name is empty")]
    EmptyName,
    #[error("icon name `{name}` contains control characters")]
    InvalidName { name: String },
    #[error("provider id `{provider}` is empty or contains ':' or '/'")]
    InvalidProvider { provider: String },
    #[error("SVG data is empty")]
    EmptySvg,
    #[error("SVG data is not an SVG document")]
    InvalidSvg,
    #[error("SVG data is {len} bytes, which exceeds the {max} byte limit")]
    SvgTooLarge { len: usize, max: usize },
    #[error("duplicate icon name `{name}`")]
    DuplicateKey { name: String },
    #[error(
        "alias `{alias}` is already used by `{existing}` and cannot also point at `{new_name}`"
    )]
    AliasCollision {
        alias: String,
        existing: String,
        new_name: String,
    },
    #[error("alias `{alias}` points at unknown icon `{target}`")]
    UnknownAliasTarget { alias: String, target: String },
}

/// Failure resolving a name against an already built pack.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
pub enum LookupError {
    #[error("icon name is empty")]
    EmptyName,
    #[error("icon name `{name}` contains control characters")]
    InvalidName { name: String },
    #[error("icon `{name}` was not found")]
    NotFound { name: String },
    #[error("icon name `{name}` is ambiguous between {}", candidates.join(", "))]
    Ambiguous {
        name: String,
        candidates: Vec<String>,
    },
}
