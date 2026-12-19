//! Build-script support.
//!
//! [`build`] reads `uiicons.json` and the local cache, then writes an icon pack
//! into `OUT_DIR`. A missing config is not created. When that file lists icons,
//! missing files are downloaded and the cache is trimmed to that set. A
//! complete cache that already matches the config does not open a socket.

mod assemble;
mod config;
mod error;
mod export;
mod paths;
mod update;

use std::path::{Path, PathBuf};

pub use error::{BuildError, MissingIcon, MissingList, UpdateReport};

use config::{empty_config, load_config, write_empty_config, write_schema};
use paths::{
    cargo_instruction, default_cache, default_config, env_path, schema_file, schema_pointer,
    write_if_changed,
};

/// Paths used by [`build_with`].
#[derive(Debug, Clone)]
pub struct BuildOptions {
    /// Downstream package root (`CARGO_MANIFEST_DIR` in a build script).
    pub manifest_dir: PathBuf,
    /// Cargo `OUT_DIR`.
    pub out_dir: PathBuf,
    /// Usually `{manifest_dir}/uiicons.json`.
    pub config_path: PathBuf,
    /// Usually `{manifest_dir}/.uiicons/cache`, or `UIICONS_CACHE_DIR`.
    pub cache_dir: PathBuf,
    /// Download icons listed in an existing config when they are not cached.
    ///
    /// [`build`][crate::build] sets this. Offline tests turn it off.
    pub fetch_missing: bool,
    /// Project-relative directory for static SVG files.
    ///
    /// `None` follows `export.directory` in `uiicons.json`. Neither this field
    /// nor a `component` block creates `public/` on its own. Set it from
    /// [`crate::build!`] with `export = "public/uiicons"`, or set it here, to
    /// opt in. A value here overrides the JSON directory.
    pub export_directory: Option<String>,
}

impl BuildOptions {
    /// Paths taken from the Cargo build-script environment.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::Env`] when `CARGO_MANIFEST_DIR` or `OUT_DIR` is missing.
    pub fn from_env() -> Result<Self, BuildError> {
        let manifest_dir = env_path("CARGO_MANIFEST_DIR")?;
        let out_dir = env_path("OUT_DIR")?;
        Ok(Self::from_manifest(manifest_dir, out_dir))
    }

    /// Build options for `manifest_dir`, with the default config and cache paths.
    #[must_use]
    pub fn from_manifest(manifest_dir: PathBuf, out_dir: PathBuf) -> Self {
        let config_path = default_config(&manifest_dir);
        let cache_dir = default_cache(&manifest_dir);
        Self {
            manifest_dir,
            out_dir,
            config_path,
            cache_dir,
            fetch_missing: true,
            export_directory: None,
        }
    }
}

/// Paths used by [`update_with`].
#[derive(Debug, Clone)]
pub struct UpdateOptions {
    /// Package root that contains `uiicons.json`.
    pub manifest_dir: PathBuf,
    /// Usually `{manifest_dir}/uiicons.json`.
    pub config_path: PathBuf,
    /// Usually `{manifest_dir}/.uiicons/cache`, or `UIICONS_CACHE_DIR`.
    pub cache_dir: PathBuf,
    /// Download again even when a cached file's ETag still matches.
    pub force: bool,
}

impl UpdateOptions {
    /// Default paths for a package root. Honors `UIICONS_CACHE_DIR` and `UIICONS_CONFIG`.
    #[must_use]
    pub fn from_manifest(manifest_dir: PathBuf) -> Self {
        let config_path = default_config(&manifest_dir);
        let cache_dir = default_cache(&manifest_dir);
        Self {
            manifest_dir,
            config_path,
            cache_dir,
            force: false,
        }
    }
}

/// Embed the icons selected by `uiicons.json`.
///
/// Call this from `build.rs`. A missing `uiicons.json` is not created; the
/// build embeds an empty pack and leaves the cache alone. When the file lists
/// icons and some are not cached, those files are downloaded and then packed.
/// Icons removed from the config are removed from the cache, so the cache
/// holds the same set the file lists. A cache that already matches does not
/// open a socket. The download does not use the GitHub REST API.
///
/// An empty `icons` map embeds nothing and still succeeds. A download that
/// fails is a warning; icons already on disk are still packed. No `public/`
/// directory is created. Opt in with `build!(export = "...")` or
/// `export.directory` in `uiicons.json`.
///
/// # Errors
///
/// Returns [`crate::Error::Build`] when the config, a cached SVG, or the
/// generated pack is unusable. A missing icon file is not an error.
pub fn build() -> Result<(), crate::Error> {
    let options = match BuildOptions::from_env() {
        Ok(options) => options,
        Err(err) => {
            report(&err);
            return Err(err.into());
        }
    };
    build_with(options)
}

/// [`build`] with explicit paths. Tests and non-Cargo callers use this.
///
/// # Errors
///
/// See [`build`].
pub fn build_with(options: BuildOptions) -> Result<(), crate::Error> {
    match build_inner(&options) {
        Ok(()) => Ok(()),
        Err(err) => {
            report(&err);
            Err(err.into())
        }
    }
}

/// Resolve the config against the cache without writing outputs.
///
/// # Errors
///
/// Returns the same cache and config errors as [`build_with`]. It does not
/// download and it does not create a config file.
pub fn check(options: &BuildOptions) -> Result<(), crate::Error> {
    let config = load_config(&options.config_path)?;
    let loaded = assemble::load_pack(&config, &options.cache_dir)?;
    if !loaded.missing.is_empty() {
        return Err(BuildError::Missing(MissingList {
            cache_dir: options.cache_dir.clone(),
            missing: loaded.missing,
        })
        .into());
    }
    Ok(())
}

/// Download the SVGs selected by `uiicons.json` into the local cache.
///
/// This is the maintenance command. It is not called by [`build`]. The current
/// directory is the package root when `CARGO_MANIFEST_DIR` is unset.
///
/// # Errors
///
/// Returns [`crate::Error::Build`] when the config is missing or a download fails.
pub fn update() -> Result<UpdateReport, crate::Error> {
    let manifest = match std::env::var("CARGO_MANIFEST_DIR") {
        Ok(dir) => PathBuf::from(dir),
        Err(_) => std::env::current_dir().map_err(|source| crate::Error::Io {
            path: PathBuf::from("."),
            source,
        })?,
    };
    update_with(UpdateOptions::from_manifest(manifest))
}

/// [`update`] with explicit paths.
///
/// # Errors
///
/// See [`update`].
pub fn update_with(options: UpdateOptions) -> Result<UpdateReport, crate::Error> {
    ensure_config(&options.config_path, &options.cache_dir)?;
    let config = load_config(&options.config_path)?;
    update::update_config(&config, &options.cache_dir, options.force).map_err(Into::into)
}

fn build_inner(options: &BuildOptions) -> Result<(), BuildError> {
    cargo_instruction(&format!(
        "rerun-if-changed={}",
        display(&options.config_path)
    ));
    cargo_instruction(&format!("rerun-if-changed={}", display(&options.cache_dir)));
    cargo_instruction("rerun-if-env-changed=UIICONS_CACHE_DIR");
    cargo_instruction("rerun-if-env-changed=UIICONS_CONFIG");

    write_schema(&schema_file(&options.cache_dir))?;
    if !options.config_path.is_file() {
        let config = empty_config();
        let icons = crate::IconPackBuilder::new().finish()?;
        return write_outputs(options, &config, &icons);
    }

    let config = load_config(&options.config_path)?;
    if options.fetch_missing && !config.icons.is_empty() {
        let loaded = assemble::load_pack(&config, &options.cache_dir)?;
        if !loaded.missing.is_empty() {
            match update::update_config(&config, &options.cache_dir, false) {
                Ok(summary) => {
                    eprintln!(
                        "uiicons: downloaded {} icon(s), {} already cached",
                        summary.downloaded, summary.unchanged
                    );
                }
                Err(err) => report(&err),
            }
        }
    }
    let planned = assemble::plan(&config, &options.cache_dir)?;
    update::retain_selected(&options.cache_dir, &planned)?;
    let loaded = assemble::load_pack(&config, &options.cache_dir)?;
    if !loaded.missing.is_empty() {
        report(&BuildError::Missing(MissingList {
            cache_dir: options.cache_dir.clone(),
            missing: loaded.missing,
        }));
    }
    write_outputs(options, &config, &loaded.icons)
}

fn ensure_config(config_path: &Path, cache_dir: &Path) -> Result<(), BuildError> {
    write_schema(&schema_file(cache_dir))?;
    if config_path.is_file() {
        return Ok(());
    }
    write_empty_config(config_path, &schema_pointer(config_path, cache_dir))
}

fn write_outputs(
    options: &BuildOptions,
    config: &config::ProjectConfig,
    icons: &crate::EmbeddedIcons,
) -> Result<(), BuildError> {
    let bytes = icons
        .to_bytes()
        .map_err(|err| BuildError::Encode(err.to_string()))?;
    let bin_path = options
        .out_dir
        .join("uiicons")
        .join("generated")
        .join("uiicons.bin");
    write_if_changed(&bin_path, &bytes)?;
    export::export_project(
        &options.manifest_dir,
        config,
        icons,
        options.export_directory.as_deref(),
    )?;
    cargo_instruction(&format!("rustc-env=UIICONS_BIN={}", display(&bin_path)));
    Ok(())
}

fn report(err: &BuildError) {
    eprintln!("uiicons: {err}");
    let line = err.to_string().replace(['\n', '\r'], " ");
    cargo_instruction(&format!("warning=uiicons: {line}"));
}

fn display(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    #[test]
    fn normal_build_modules_do_not_open_the_network() {
        let sources = [
            include_str!("mod.rs"),
            include_str!("assemble.rs"),
            include_str!("config.rs"),
            include_str!("export.rs"),
            include_str!("paths.rs"),
            include_str!("error.rs"),
        ];
        for source in sources {
            let host = concat!("github", ".com");
            let client = concat!("req", "west");
            let lower = source.to_ascii_lowercase();
            assert!(
                !lower.contains(host) && !lower.contains(client),
                "build module references the network"
            );
        }
    }
}
