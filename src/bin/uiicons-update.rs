//! Download the icons selected by `uiicons.json` into `.uiicons/cache`.
//!
//! ```text
//! uiicons-update [--manifest DIR] [--config PATH] [--cache DIR] [--force] [--check]
//! ```
//!
//! `--check` does not use the network. It only reports whether the cache
//! already satisfies the config. Normal `cargo build` never runs this binary.

use std::path::PathBuf;
use std::process::ExitCode;

use uiicons::{check, update_with, BuildOptions, UpdateOptions};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("uiicons-update: {err}");
            ExitCode::from(1)
        }
    }
}

fn run() -> Result<(), uiicons::Error> {
    let mut args = std::env::args().skip(1);
    let mut manifest = std::env::current_dir().map_err(|source| uiicons::Error::Io {
        path: PathBuf::from("."),
        source,
    })?;
    let mut config = None;
    let mut cache = None;
    let mut force = false;
    let mut check_only = false;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                println!(
                    "uiicons-update [--manifest DIR] [--config PATH] [--cache DIR] [--force] [--check]\n\n\
                     Download the SVGs selected in uiicons.json into the local cache.\n\
                     Does not call the GitHub REST API. A normal cargo build does not run this."
                );
                return Ok(());
            }
            "--force" => force = true,
            "--check" => check_only = true,
            "--manifest" => manifest = PathBuf::from(need(&mut args, "--manifest")?),
            "--config" => config = Some(PathBuf::from(need(&mut args, "--config")?)),
            "--cache" => cache = Some(PathBuf::from(need(&mut args, "--cache")?)),
            other => {
                return Err(uiicons::Error::Build(uiicons::BuildError::Download {
                    key: other.to_string(),
                    icon: String::new(),
                    provider: String::new(),
                    detail: "unknown argument; try --help".to_string(),
                }));
            }
        }
    }

    if check_only {
        let mut options = BuildOptions::from_manifest(manifest, std::env::temp_dir());
        if let Some(path) = config {
            options.config_path = path;
        }
        if let Some(path) = cache {
            options.cache_dir = path;
        }
        check(&options)?;
        println!("uiicons cache satisfies {}", options.config_path.display());
        return Ok(());
    }

    let mut options = UpdateOptions::from_manifest(manifest);
    if let Some(path) = config {
        options.config_path = path;
    }
    if let Some(path) = cache {
        options.cache_dir = path;
    }
    options.force = force;
    let report = update_with(options)?;
    println!(
        "updated icon cache: {} downloaded, {} unchanged, {} aliases discovered",
        report.downloaded, report.unchanged, report.aliases_discovered
    );
    Ok(())
}

fn need(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, uiicons::Error> {
    args.next().ok_or_else(|| {
        uiicons::Error::Build(uiicons::BuildError::Download {
            key: flag.to_string(),
            icon: String::new(),
            provider: String::new(),
            detail: "missing value".to_string(),
        })
    })
}
