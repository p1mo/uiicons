//! Embed a chosen set of SVG icons and serve them to a frontend.
//!
//! Icons are selected in `uiicons.json`. A build script packs those SVGs into
//! one binary blob. At runtime every configured name, explicit alias, and
//! provider-qualified name resolves to the **same** bytes. Aliases do not copy
//! the SVG.
//!
//! # Offline builds
//!
//! [`build`] does not call the GitHub API. A missing `uiicons.json` is left
//! missing: the build embeds an empty pack and does not write a sample config
//! or trim the cache. When the file lists icons, missing files are downloaded
//! the same way [`update`] downloads them, and the cache is then trimmed so it
//! holds only those icons. A cache that already matches the config is left
//! untouched. A failed download is a warning; the build still succeeds.
//!
//! # Example
//!
//! `build.rs`:
//!
//! ```ignore
//! fn main() {
//!     if let Err(err) = uiicons::build() {
//!         eprintln!("{err}");
//!         std::process::exit(1);
//!     }
//! }
//! ```
//!
//! That call embeds icons. It does not create a `public/` directory. To also
//! write static SVGs, opt in from the build macro or from `uiicons.json`:
//!
//! ```ignore
//! fn main() {
//!     if let Err(err) = uiicons::build!(export = "public/uiicons") {
//!         eprintln!("{err}");
//!         std::process::exit(1);
//!     }
//! }
//! ```
//!
//! Application code, after `build()` has run:
//!
//! ```ignore
//! let icons = uiicons::embedded_icons!();
//! let svg = icons.get("home");
//! let same = icons.get("lucide:house");
//! ```
//!
//! Packs can also be built in memory. That is how tests construct icons, and
//! how you embed an SVG that does not come from a provider:
//!
//! ```
//! use uiicons::{IconPackBuilder, IconSpec};
//!
//! # fn main() -> Result<(), uiicons::PackError> {
//! let svg = br#"<svg xmlns="http://www.w3.org/2000/svg"></svg>"#;
//! let mut pack = IconPackBuilder::new();
//! pack.add(IconSpec {
//!     key: "home",
//!     svg,
//!     provider: "lucide",
//!     kind: "default",
//!     icon: "house",
//!     aliases: &["house-home"],
//!     auto_aliases: &[],
//! })?;
//! let icons = pack.finish()?;
//! assert!(std::ptr::eq(
//!     icons.get("home").unwrap(),
//!     icons.get("lucide:house").unwrap()
//! ));
//! # Ok(())
//! # }
//! ```
//!
//! Provider ids, alias rules, and the update command are documented in the
//! crate README and in `docs/`.

#[cfg(feature = "build")]
mod build;
mod error;
mod holder;
mod names;
mod pack;
pub mod providers;

pub use error::{Error, LookupError, PackError};
pub use holder::{EmbeddedIcons, Iter, ResolvedIcon};
pub use names::{normalize_name, NameReject};
pub use pack::{IconPackBuilder, IconSpec};

#[cfg(feature = "build")]
pub use build::{
    build, build_with, check, update, update_with, BuildError, BuildOptions, MissingIcon,
    MissingList, UpdateOptions, UpdateReport,
};

/// Old spelling of [`EmbeddedIcons`].
#[deprecated(note = "renamed to EmbeddedIcons")]
pub type EmbededIcons = EmbeddedIcons;

/// Load the pack written by [`build`].
///
/// The build script publishes the absolute path in the `UIICONS_BIN`
/// environment variable. Invoke the macro from the package whose `build.rs`
/// calls [`build`], not from this crate's own sources.
///
/// This macro does not write files. A `public/` directory is created only when
/// `build!(export = "...")` is used, or when `export.directory` is set in
/// `uiicons.json`. A `component` block does not create one.
///
/// [`build`]: crate::build()
#[macro_export]
macro_rules! embedded_icons {
    () => {
        $crate::EmbeddedIcons::load(include_bytes!(env!("UIICONS_BIN")))
    };
}

/// Old spelling of [`embedded_icons`].
#[deprecated(note = "renamed to embedded_icons")]
#[macro_export]
macro_rules! embeded_icons {
    () => {
        $crate::embedded_icons!()
    };
}

/// Run [`build`] from `build.rs`, optionally exporting static files.
///
/// With no arguments this is [`build`]: icons are embedded and no `public/`
/// directory is created. `export = "..."` writes filesystem-safe SVGs (and
/// `ui-icon.js` when a component is configured) into that project-relative
/// directory. It overrides `export.directory` in `uiicons.json`.
///
/// # Examples
///
/// ```ignore
/// fn main() {
///     if let Err(err) = uiicons::build!() {
///         eprintln!("{err}");
///         std::process::exit(1);
///     }
/// }
/// ```
///
/// ```ignore
/// fn main() {
///     if let Err(err) = uiicons::build!(export = "public/uiicons") {
///         eprintln!("{err}");
///         std::process::exit(1);
///     }
/// }
/// ```
///
/// [`build`]: crate::build()
#[cfg(feature = "build")]
#[macro_export]
macro_rules! build {
    () => {
        $crate::build()
    };
    (export = $dir:literal) => {{
        match $crate::BuildOptions::from_env() {
            ::core::result::Result::Ok(mut options) => {
                options.export_directory =
                    ::core::option::Option::Some(::std::string::ToString::to_string($dir));
                $crate::build_with(options)
            }
            ::core::result::Result::Err(err) => {
                ::core::result::Result::Err(::core::convert::Into::into(err))
            }
        }
    }};
}
