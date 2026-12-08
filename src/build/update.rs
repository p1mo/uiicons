//! Explicit icon download. This is the only module that opens network connections.
//!
//! It does **not** call the GitHub REST API. Files are fetched from
//! `raw.githubusercontent.com`, with jsDelivr as a fallback. `build` calls
//! into this module only when `uiicons.json` lists icons that are not cached,
//! and after a successful download the cache is trimmed to that set.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use serde::Deserialize;

use crate::names::{contains_svg_tag, MAX_SVG_BYTES};
use crate::providers::{Metadata, Provider};

use super::assemble::{self, PlannedIcon};
use super::config::ProjectConfig;
use super::error::{BuildError, UpdateReport};
use super::paths::{read_to_string, safe_join, write_if_changed};

pub(crate) fn update_config(
    config: &ProjectConfig,
    cache: &Path,
    force: bool,
) -> Result<UpdateReport, BuildError> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(format!(
            "uiicons/{} (+https://github.com/p1mo/uiicons)",
            env!("CARGO_PKG_VERSION")
        ))
        .timeout(Duration::from_secs(45))
        .build()
        .map_err(|err| BuildError::Http {
            url: "client".to_string(),
            message: err.to_string(),
        })?;
    let planned = assemble::plan(config, cache)?;
    let mut etags = load_etags(cache)?;
    let mut downloaded = 0;
    let mut unchanged = 0;
    let mut aliases: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();

    for icon in &planned {
        let mut saved = false;
        let mut network_error: Option<BuildError> = None;
        for candidate in &icon.candidates {
            let fetched = fetch_svg(&client, cache, icon, &candidate.relative, &mut etags, force);
            match fetched {
                Ok(Fetch::Downloaded) => {
                    downloaded += 1;
                    saved = true;
                }
                Ok(Fetch::NotModified) => {
                    unchanged += 1;
                    saved = true;
                }
                Ok(Fetch::Missing) => continue,
                Err(err) => {
                    network_error = Some(err);
                    continue;
                }
            }
            if icon.provider.metadata == Metadata::JsonSidecar {
                absorb_sidecar(
                    &client,
                    cache,
                    icon.provider,
                    &candidate.relative,
                    &candidate.stem,
                    &mut aliases,
                )?;
            }
            break;
        }
        if !saved {
            save_etags(cache, &etags)?;
            let detail = network_error
                .map(|err| err.to_string())
                .unwrap_or_else(|| "every candidate returned 404".to_string());
            return Err(BuildError::Download {
                key: icon.key.clone(),
                icon: icon.requested.clone(),
                provider: icon.provider.id().to_string(),
                detail,
            });
        }
    }

    save_etags(cache, &etags)?;
    let mut aliases_discovered = 0;
    let mut touched: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for icon in &planned {
        if icon.provider.metadata == Metadata::JsonSidecar {
            touched.entry(icon.provider.id().to_string()).or_default();
        }
    }
    for (provider, names) in aliases {
        aliases_discovered += names.len();
        touched.insert(provider, names);
    }
    for (provider, names) in touched {
        let path = assemble::alias_file(cache, &provider);
        let json = serde_json::to_string_pretty(&names)
            .map_err(|err| BuildError::Schema(err.to_string()))?;
        write_if_changed(&path, json.as_bytes())?;
    }
    retain_selected(cache, &planned)?;
    Ok(UpdateReport {
        downloaded,
        unchanged,
        aliases_discovered,
    })
}

/// Drop cached files that the current config does not use.
///
/// The cache keeps the SVG that each selected icon resolved to, plus a Lucide
/// sidecar when that SVG is present. Everything else, including icons removed
/// from `uiicons.json`, is deleted. ETags and discovered aliases are trimmed
/// to the same set.
pub(crate) fn retain_selected(cache: &Path, planned: &[PlannedIcon]) -> Result<usize, BuildError> {
    if !cache.exists() {
        return Ok(0);
    }
    let mut keep = BTreeSet::new();
    let mut stems: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for icon in planned {
        for candidate in &icon.candidates {
            let path = safe_join(&cache.join(icon.provider.id()), &candidate.relative)?;
            if !path.is_file() {
                continue;
            }
            keep.insert(path.clone());
            stems
                .entry(icon.provider.id().to_string())
                .or_default()
                .insert(candidate.stem.clone());
            if icon.provider.metadata == Metadata::JsonSidecar {
                let sidecar = path.with_extension("json");
                if sidecar.is_file() {
                    keep.insert(sidecar);
                }
            }
            break;
        }
    }
    let removed = sweep(cache, &keep)?;
    let mut etags = load_etags(cache)?;
    let etag_count = etags.len();
    etags.retain(|key, _| keep.contains(&joined(cache, key)));
    if etags.len() != etag_count || (planned.is_empty() && etag_path(cache).is_file()) {
        save_etags(cache, &etags)?;
    }
    trim_aliases(cache, &stems)?;
    Ok(removed)
}

fn joined(cache: &Path, key: &str) -> PathBuf {
    let mut path = cache.to_path_buf();
    for part in key.split('/') {
        if !part.is_empty() {
            path.push(part);
        }
    }
    path
}

fn sweep(dir: &Path, keep: &BTreeSet<PathBuf>) -> Result<usize, BuildError> {
    let mut removed = 0;
    let mut entries = Vec::new();
    for entry in fs::read_dir(dir).map_err(|source| BuildError::read(dir, source))? {
        let entry = entry.map_err(|source| BuildError::read(dir, source))?;
        entries.push(entry.path());
    }
    for path in entries {
        if path.is_dir() {
            removed += sweep(&path, keep)?;
            let empty = fs::read_dir(&path)
                .map_err(|source| BuildError::read(&path, source))?
                .next()
                .is_none();
            if empty && !is_meta(&path) {
                fs::remove_dir(&path).map_err(|source| BuildError::write(&path, source))?;
            }
        } else if is_meta(&path) {
            continue;
        } else if !keep.contains(&path) {
            fs::remove_file(&path).map_err(|source| BuildError::write(&path, source))?;
            removed += 1;
        }
    }
    Ok(removed)
}

fn is_meta(path: &Path) -> bool {
    path.components()
        .any(|component| component.as_os_str() == "_meta")
}

fn trim_aliases(
    cache: &Path,
    stems: &BTreeMap<String, BTreeSet<String>>,
) -> Result<(), BuildError> {
    let dir = cache.join("_meta").join("aliases");
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(&dir).map_err(|source| BuildError::read(&dir, source))? {
        let entry = entry.map_err(|source| BuildError::read(&dir, source))?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let provider = path
            .file_stem()
            .and_then(|name| name.to_str())
            .unwrap_or("");
        let Some(kept) = stems.get(provider) else {
            fs::remove_file(&path).map_err(|source| BuildError::write(&path, source))?;
            continue;
        };
        let text = read_to_string(&path)?;
        let mut map: BTreeMap<String, String> = serde_json::from_str(&text).unwrap_or_default();
        map.retain(|_, stem| kept.iter().any(|kept| kept.eq_ignore_ascii_case(stem)));
        if map.is_empty() {
            fs::remove_file(&path).map_err(|source| BuildError::write(&path, source))?;
        } else {
            let json = serde_json::to_string_pretty(&map)
                .map_err(|err| BuildError::Schema(err.to_string()))?;
            write_if_changed(&path, json.as_bytes())?;
        }
    }
    Ok(())
}

enum Fetch {
    Downloaded,
    NotModified,
    Missing,
}

fn fetch_svg(
    client: &reqwest::blocking::Client,
    cache: &Path,
    icon: &PlannedIcon,
    relative: &str,
    etags: &mut BTreeMap<String, String>,
    force: bool,
) -> Result<Fetch, BuildError> {
    let destination = safe_join(&cache.join(icon.provider.id()), relative)?;
    let key = format!("{}/{}", icon.provider.id(), relative);
    let urls = download_urls(
        icon.provider.owner,
        icon.provider.repo,
        icon.provider.branch,
        relative,
    );
    let mut last_error: Option<BuildError> = None;
    for url in &urls {
        let etag = if force {
            None
        } else {
            etags.get(&key).cloned()
        };
        match fetch_url(client, url, etag.as_deref(), &destination) {
            Ok(UrlFetch::NotFound) => {}
            Ok(UrlFetch::NotModified) => {
                if destination.is_file() {
                    return Ok(Fetch::NotModified);
                }
            }
            Ok(UrlFetch::Body { bytes, etag }) => {
                if !contains_svg_tag(&bytes) {
                    last_error = Some(BuildError::Http {
                        url: url.clone(),
                        message: "response was not an SVG document".to_string(),
                    });
                    continue;
                }
                write_if_changed(&destination, &bytes)?;
                if let Some(etag) = etag {
                    etags.insert(key, etag);
                } else {
                    etags.remove(&key);
                }
                return Ok(Fetch::Downloaded);
            }
            Ok(UrlFetch::Failed(err)) | Err(err) => last_error = Some(err),
        }
    }
    match last_error {
        Some(err) => Err(err),
        None => Ok(Fetch::Missing),
    }
}

enum UrlFetch {
    NotFound,
    NotModified,
    Body {
        bytes: Vec<u8>,
        etag: Option<String>,
    },
    Failed(BuildError),
}

fn fetch_url(
    client: &reqwest::blocking::Client,
    url: &str,
    etag: Option<&str>,
    destination: &Path,
) -> Result<UrlFetch, BuildError> {
    let mut conditional = etag;
    for pass in 0..2 {
        match request(client, url, conditional) {
            Ok(UrlFetch::NotModified) if pass == 0 && !destination.is_file() => {
                conditional = None;
            }
            other => return other,
        }
    }
    request(client, url, None)
}

fn request(
    client: &reqwest::blocking::Client,
    url: &str,
    etag: Option<&str>,
) -> Result<UrlFetch, BuildError> {
    let mut attempt = 0;
    loop {
        attempt += 1;
        let mut builder = client.get(url);
        if let Some(etag) = etag {
            builder = builder.header(reqwest::header::IF_NONE_MATCH, etag);
        }
        let response = match builder.send() {
            Ok(response) => response,
            Err(_err) if attempt < 3 => {
                sleep_backoff(attempt);
                continue;
            }
            Err(err) => {
                return Ok(UrlFetch::Failed(BuildError::Http {
                    url: url.to_string(),
                    message: err.to_string(),
                }));
            }
        };
        let status = response.status().as_u16();
        if status == 404 || status == 410 {
            return Ok(UrlFetch::NotFound);
        }
        if status == 304 {
            return Ok(UrlFetch::NotModified);
        }
        if status == 200 {
            let etag = response
                .headers()
                .get(reqwest::header::ETAG)
                .and_then(|value| value.to_str().ok())
                .map(ToOwned::to_owned);
            let mut bytes = Vec::new();
            response
                .take(u64::try_from(MAX_SVG_BYTES + 1).unwrap_or(u64::MAX))
                .read_to_end(&mut bytes)
                .map_err(|err| BuildError::Http {
                    url: url.to_string(),
                    message: err.to_string(),
                })?;
            if bytes.len() > MAX_SVG_BYTES {
                return Ok(UrlFetch::Failed(BuildError::InvalidSvg {
                    path: PathBuf::from(url),
                    reason: format!("{MAX_SVG_BYTES} byte limit exceeded"),
                }));
            }
            return Ok(UrlFetch::Body { bytes, etag });
        }
        if retryable_status(status) && attempt < 3 {
            sleep_backoff(attempt);
            continue;
        }
        return Ok(UrlFetch::Failed(BuildError::HttpStatus {
            url: url.to_string(),
            status,
        }));
    }
}

fn absorb_sidecar(
    client: &reqwest::blocking::Client,
    cache: &Path,
    provider: &Provider,
    svg_relative: &str,
    stem: &str,
    aliases: &mut BTreeMap<String, BTreeMap<String, String>>,
) -> Result<(), BuildError> {
    let Some(json_relative) = svg_relative
        .strip_suffix(".svg")
        .map(|prefix| format!("{prefix}.json"))
    else {
        return Ok(());
    };
    let destination = safe_join(&cache.join(provider.id()), &json_relative)?;
    let urls = download_urls(
        provider.owner,
        provider.repo,
        provider.branch,
        &json_relative,
    );
    for url in &urls {
        match request(client, url, None) {
            Ok(UrlFetch::Body { bytes, .. }) => {
                let text = String::from_utf8_lossy(&bytes);
                let trimmed = text.trim_start();
                if !trimmed.starts_with('{') {
                    return Ok(());
                }
                write_if_changed(&destination, &bytes)?;
                if let Some(map) = aliases.get_mut(provider.id()) {
                    merge_lucide_aliases(map, stem, trimmed);
                } else {
                    let mut map = BTreeMap::new();
                    merge_lucide_aliases(&mut map, stem, trimmed);
                    aliases.insert(provider.id().to_string(), map);
                }
                return Ok(());
            }
            Ok(UrlFetch::NotFound | UrlFetch::NotModified) => {}
            Ok(UrlFetch::Failed(_)) => {}
            Err(_) => {}
        }
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
struct LucideMeta {
    #[serde(default)]
    aliases: Vec<LucideAlias>,
}

#[derive(Debug, Deserialize)]
struct LucideAlias {
    name: String,
}

fn merge_lucide_aliases(map: &mut BTreeMap<String, String>, stem: &str, json: &str) {
    let Ok(meta) = serde_json::from_str::<LucideMeta>(json) else {
        return;
    };
    for alias in meta.aliases {
        let name = alias.name.trim().to_ascii_lowercase();
        if !name.is_empty() && !name.eq_ignore_ascii_case(stem) && !name.contains(['\n', '\0']) {
            map.insert(name, stem.to_string());
        }
    }
}

fn etag_path(cache: &Path) -> PathBuf {
    cache.join("_meta").join("etags.json")
}

fn load_etags(cache: &Path) -> Result<BTreeMap<String, String>, BuildError> {
    let path = etag_path(cache);
    if !path.is_file() {
        return Ok(BTreeMap::new());
    }
    let text = read_to_string(&path)?;
    serde_json::from_str(&text).map_err(|err| BuildError::CacheMeta {
        path,
        message: err.to_string(),
    })
}

fn save_etags(cache: &Path, etags: &BTreeMap<String, String>) -> Result<(), BuildError> {
    let json =
        serde_json::to_string_pretty(etags).map_err(|err| BuildError::Schema(err.to_string()))?;
    write_if_changed(&etag_path(cache), json.as_bytes())
}

pub(crate) fn download_urls(owner: &str, repo: &str, branch: &str, relative: &str) -> [String; 2] {
    let encoded = relative
        .split('/')
        .map(encode_component)
        .collect::<Vec<_>>()
        .join("/");
    [
        format!("https://raw.githubusercontent.com/{owner}/{repo}/{branch}/{encoded}"),
        format!("https://cdn.jsdelivr.net/gh/{owner}/{repo}@{branch}/{encoded}"),
    ]
}

fn encode_component(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

pub(crate) fn retryable_status(status: u16) -> bool {
    matches!(status, 408 | 425 | 429 | 500 | 502 | 503 | 504)
}

fn sleep_backoff(attempt: u32) {
    thread::sleep(Duration::from_millis(200 * u64::from(attempt)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_avoid_the_github_api() {
        let urls = download_urls("lucide-icons", "lucide", "main", "icons/house.svg");
        assert_eq!(
            urls[0],
            "https://raw.githubusercontent.com/lucide-icons/lucide/main/icons/house.svg"
        );
        assert_eq!(
            urls[1],
            "https://cdn.jsdelivr.net/gh/lucide-icons/lucide@main/icons/house.svg"
        );
        for url in &urls {
            assert!(!url.contains(concat!("api.", "github.com")));
        }
        let encoded = download_urls("twbs", "icons", "main", "icons/a b.svg");
        assert!(encoded[0].contains("icons/a%20b.svg"));
    }

    #[test]
    fn retryable_statuses_are_transient() {
        assert!(retryable_status(429));
        assert!(retryable_status(503));
        assert!(!retryable_status(404));
        assert!(!retryable_status(200));
    }

    #[test]
    fn lucide_alias_json_is_recorded_without_copying_the_stem() {
        let mut map = BTreeMap::new();
        merge_lucide_aliases(
            &mut map,
            "house",
            r#"{"aliases":[{"name":"home","deprecated":true},{"name":"house"}]}"#,
        );
        assert_eq!(map.get("home").map(String::as_str), Some("house"));
        assert!(!map.contains_key("house"));
    }

    #[test]
    fn update_source_does_not_call_the_github_rest_api() {
        let source = include_str!("update.rs");
        let needle = concat!("api.", "github.com");
        assert!(!source.contains(needle));
        assert!(source.contains("raw.githubusercontent.com"));
    }
}
