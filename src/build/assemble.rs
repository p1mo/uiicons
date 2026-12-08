use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::names::validate_svg;
use crate::pack::{IconPackBuilder, IconSpec};
use crate::providers::{self, icon_path_exact, Provider};
use crate::EmbeddedIcons;

use super::config::ProjectConfig;
use super::error::{BuildError, MissingIcon};
use super::paths::{read_to_string, safe_join};

pub(crate) struct Candidate {
    pub stem: String,
    pub relative: String,
}

pub(crate) struct PlannedIcon {
    pub key: String,
    pub provider: &'static Provider,
    pub kind: String,
    pub requested: String,
    pub aliases: Vec<String>,
    pub candidates: Vec<Candidate>,
}

pub(crate) fn alias_file(cache: &Path, provider: &str) -> PathBuf {
    cache
        .join("_meta")
        .join("aliases")
        .join(format!("{provider}.json"))
}

pub(crate) fn load_discovered(
    cache: &Path,
    provider: &str,
) -> Result<BTreeMap<String, String>, BuildError> {
    let path = alias_file(cache, provider);
    if !path.is_file() {
        return Ok(BTreeMap::new());
    }
    let text = read_to_string(&path)?;
    serde_json::from_str(&text).map_err(|err| BuildError::CacheMeta {
        path,
        message: err.to_string(),
    })
}

pub(crate) fn plan(config: &ProjectConfig, cache: &Path) -> Result<Vec<PlannedIcon>, BuildError> {
    let known = providers::canonical_ids().join(", ");
    let mut planned = Vec::with_capacity(config.icons.len());
    for (key, icon) in &config.icons {
        let provider = providers::get(&icon.source).ok_or_else(|| BuildError::UnknownProvider {
            name: icon.source.clone(),
            known: known.clone(),
        })?;
        let kind = icon.kind.as_deref().unwrap_or("default").trim();
        if kind.is_empty() {
            return Err(providers::PathError::UnknownKind {
                provider: provider.id().to_string(),
                kind: kind.to_string(),
                known: provider
                    .kinds
                    .iter()
                    .map(|item| item.id)
                    .collect::<Vec<_>>()
                    .join(", "),
            }
            .into());
        }
        let discovered = load_discovered(cache, provider.id())?;
        let candidates = candidates_for(provider, kind, icon.icon.trim(), &discovered)?;
        planned.push(PlannedIcon {
            key: key.clone(),
            provider,
            kind: provider
                .kind(kind)
                .map(|item| item.id)
                .unwrap_or(kind)
                .to_string(),
            requested: icon.icon.trim().to_string(),
            aliases: icon.aliases.clone(),
            candidates,
        });
    }
    Ok(planned)
}

pub(crate) fn candidates_for(
    provider: &Provider,
    kind: &str,
    requested: &str,
    discovered: &BTreeMap<String, String>,
) -> Result<Vec<Candidate>, BuildError> {
    let mut stems = Vec::new();
    if let Some(alias) = provider.file_alias(requested) {
        stems.push(alias.to_string());
    }
    if !stems
        .iter()
        .any(|stem| stem.eq_ignore_ascii_case(requested))
    {
        stems.push(requested.to_string());
    }
    if let Some(stem) = discovered.get(&requested.to_ascii_lowercase()) {
        if !stems
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(stem))
        {
            stems.push(stem.clone());
        }
    }
    let mut candidates = Vec::with_capacity(stems.len());
    for stem in stems {
        let relative = icon_path_exact(provider, kind, &stem)?;
        candidates.push(Candidate { stem, relative });
    }
    Ok(candidates)
}

pub(crate) struct LoadedPack {
    pub icons: EmbeddedIcons,
    pub missing: Vec<MissingIcon>,
}

pub(crate) fn load_pack(config: &ProjectConfig, cache: &Path) -> Result<LoadedPack, BuildError> {
    let planned = plan(config, cache)?;
    let mut missing = Vec::new();
    let mut builder = IconPackBuilder::new();
    for icon in &planned {
        let Some(hit) = read_first(cache, icon)? else {
            missing.push(MissingIcon {
                key: icon.key.clone(),
                provider: icon.provider.id().to_string(),
                tried: icon
                    .candidates
                    .iter()
                    .map(|candidate| candidate.relative.clone())
                    .collect(),
            });
            continue;
        };
        let discovered = load_discovered(cache, icon.provider.id())?;
        let autos = automatic_aliases(icon, &hit.stem, &discovered);
        let alias_refs: Vec<&str> = icon.aliases.iter().map(String::as_str).collect();
        let auto_refs: Vec<&str> = autos.iter().map(String::as_str).collect();
        builder.add(IconSpec {
            key: &icon.key,
            svg: &hit.bytes,
            provider: icon.provider.id(),
            kind: &icon.kind,
            icon: &hit.stem,
            aliases: &alias_refs,
            auto_aliases: &auto_refs,
        })?;
    }
    for (alias, target) in &config.aliases {
        if missing.iter().any(|icon| same_key(&icon.key, target)) {
            continue;
        }
        builder.add_global_alias(alias, target)?;
    }
    Ok(LoadedPack {
        icons: builder.finish()?,
        missing,
    })
}

fn same_key(key: &str, target: &str) -> bool {
    match (
        crate::names::normalize_name(key),
        crate::names::normalize_name(target),
    ) {
        (Ok(key), Ok(target)) => key.as_ref() == target.as_ref(),
        _ => key.eq_ignore_ascii_case(target.trim()),
    }
}

struct CachedSvg {
    stem: String,
    bytes: Vec<u8>,
}

fn read_first(cache: &Path, icon: &PlannedIcon) -> Result<Option<CachedSvg>, BuildError> {
    for candidate in &icon.candidates {
        let path = safe_join(&cache.join(icon.provider.id()), &candidate.relative)?;
        if !path.is_file() {
            continue;
        }
        let bytes = fs::read(&path).map_err(|source| BuildError::read(&path, source))?;
        validate_svg(&bytes).map_err(|err| BuildError::InvalidSvg {
            path,
            reason: err.to_string(),
        })?;
        return Ok(Some(CachedSvg {
            stem: candidate.stem.clone(),
            bytes,
        }));
    }
    Ok(None)
}

fn automatic_aliases(
    icon: &PlannedIcon,
    resolved: &str,
    discovered: &BTreeMap<String, String>,
) -> Vec<String> {
    let mut names = vec![resolved.to_string(), icon.requested.clone()];
    for (alias, stem) in icon.provider.file_aliases {
        if stem.eq_ignore_ascii_case(resolved) {
            names.push((*alias).to_string());
        }
    }
    for (alias, stem) in discovered {
        if stem.eq_ignore_ascii_case(resolved) {
            names.push(alias.clone());
        }
    }
    names.sort();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers;
    use std::collections::BTreeMap;

    #[test]
    fn lucide_home_tries_house_before_the_literal_name() {
        let provider = providers::get("lucide").unwrap();
        let candidates = candidates_for(provider, "default", "home", &BTreeMap::new()).unwrap();
        assert_eq!(candidates[0].relative, "icons/house.svg");
        assert_eq!(candidates[1].relative, "icons/home.svg");
    }

    #[test]
    fn google_sharp_path_has_a_single_category() {
        let provider = providers::get("google").unwrap();
        let candidates = candidates_for(provider, "sharp", "action/123", &BTreeMap::new()).unwrap();
        assert_eq!(
            candidates[0].relative,
            "src/action/123/materialiconssharp/24px.svg"
        );
    }
}
