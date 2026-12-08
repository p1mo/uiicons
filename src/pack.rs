//! Build an [`EmbeddedIcons`](crate::EmbeddedIcons) pack with shared payloads and aliases.

use std::collections::BTreeMap;

use crate::error::PackError;
use crate::holder::{EmbeddedIcons, EntryDraft};
use crate::names::{normalize_owned, validate_svg};

/// One icon to insert into a pack.
///
/// `aliases` are explicit: a conflict with another explicit name is an error.
/// `auto_aliases` are best-effort: a conflict with an explicit name is ignored,
/// and a conflict between two different icons makes the name ambiguous instead
/// of picking a winner.
#[derive(Debug, Clone, Copy)]
pub struct IconSpec<'a> {
    /// Configured name. This is the canonical key.
    pub key: &'a str,
    /// SVG document. Identical bytes are stored once.
    pub svg: &'a [u8],
    /// Canonical provider id, or `""` to skip qualified names.
    pub provider: &'a str,
    /// Kind id stored on the resolved icon. Use `"default"` when there is none.
    pub kind: &'a str,
    /// Upstream icon stem (or `category/name`) after alias-to-file resolution.
    pub icon: &'a str,
    /// Explicit extra names. Collisions are errors.
    pub aliases: &'a [&'a str],
    /// Additional automatic names (provider synonyms, discovered aliases).
    pub auto_aliases: &'a [&'a str],
}

#[derive(Debug)]
struct Item {
    key: String,
    blob: u32,
    provider: String,
    kind: String,
    icon: String,
    aliases: Vec<String>,
    auto_aliases: Vec<String>,
}

#[derive(Clone)]
struct Target {
    blob: u32,
    canonical: String,
    provider: String,
    kind: String,
}

enum Slot {
    Explicit(Target),
    Auto(Target),
    Ambiguous(Vec<String>),
}

/// Collects icons, deduplicates identical SVG bytes, and applies alias rules.
///
/// # Alias priority
///
/// 1. Canonical keys and explicit aliases (including global aliases). Two
///    explicit names that point at different payloads are a hard error.
/// 2. Automatic names fill only names that are still free. They never override
///    an explicit name.
/// 3. When two automatic names point at different payloads, the name is stored
///    as ambiguous. [`EmbeddedIcons::get`](crate::EmbeddedIcons::get) returns
///    `None` and [`try_get`](crate::EmbeddedIcons::try_get) returns
///    [`LookupError::Ambiguous`](crate::LookupError::Ambiguous). Qualified
///    names (`provider:icon`, `provider:kind:icon`) stay unique.
#[derive(Debug, Default)]
pub struct IconPackBuilder {
    blobs: Vec<Vec<u8>>,
    blob_index: BTreeMap<u64, Vec<u32>>,
    items: Vec<Item>,
    global_aliases: Vec<(String, String)>,
}

impl IconPackBuilder {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert one icon.
    ///
    /// # Errors
    ///
    /// Returns [`PackError`] for an empty or invalid name, a bad provider id,
    /// SVG that is empty, too large, or not an SVG, or a duplicate key.
    pub fn add(&mut self, spec: IconSpec<'_>) -> Result<(), PackError> {
        let key = normalize_owned(spec.key)?;
        if self.items.iter().any(|item| item.key == key) {
            return Err(PackError::DuplicateKey { name: key });
        }
        let provider = normalize_provider_label(spec.provider)?;
        let kind = {
            let kind = spec.kind.trim();
            if kind.is_empty() {
                "default".to_string()
            } else {
                kind.to_ascii_lowercase()
            }
        };
        let icon = spec.icon.trim().to_string();
        if icon.is_empty() {
            return Err(PackError::EmptyName);
        }
        validate_svg(spec.svg)?;
        let mut aliases = Vec::with_capacity(spec.aliases.len());
        for alias in spec.aliases {
            aliases.push(normalize_owned(alias)?);
        }
        let mut auto_aliases = Vec::with_capacity(spec.auto_aliases.len());
        for alias in spec.auto_aliases {
            auto_aliases.push(normalize_owned(alias)?);
        }
        let blob = self.intern(spec.svg);
        self.items.push(Item {
            key,
            blob,
            provider,
            kind,
            icon,
            aliases,
            auto_aliases,
        });
        Ok(())
    }

    /// Register an explicit alias that points at a canonical key.
    ///
    /// The target must be a key passed to [`Self::add`]. The check happens in
    /// [`Self::finish`] so aliases can be declared in any order.
    ///
    /// # Errors
    ///
    /// Returns [`PackError::EmptyName`] or [`PackError::InvalidName`] when
    /// either string is unusable. A missing target or a collision is reported
    /// by [`Self::finish`].
    pub fn add_global_alias(&mut self, alias: &str, canonical: &str) -> Result<(), PackError> {
        let alias = normalize_owned(alias)?;
        let canonical = normalize_owned(canonical)?;
        self.global_aliases.push((alias, canonical));
        Ok(())
    }

    /// Finish the pack.
    ///
    /// # Errors
    ///
    /// Returns [`PackError::AliasCollision`] when two explicit names disagree,
    /// or [`PackError::UnknownAliasTarget`] when a global alias is dangling.
    pub fn finish(self) -> Result<EmbeddedIcons, PackError> {
        let mut slots: BTreeMap<String, Slot> = BTreeMap::new();
        for item in &self.items {
            insert_explicit(
                &mut slots,
                item.key.clone(),
                Target {
                    blob: item.blob,
                    canonical: item.key.clone(),
                    provider: item.provider.clone(),
                    kind: item.kind.clone(),
                },
            )?;
        }
        for item in &self.items {
            let target = target_of(item);
            for alias in &item.aliases {
                insert_explicit(&mut slots, alias.clone(), target.clone())?;
            }
        }
        for (alias, canonical) in &self.global_aliases {
            let Some(item) = self.items.iter().find(|item| item.key == *canonical) else {
                return Err(PackError::UnknownAliasTarget {
                    alias: alias.clone(),
                    target: canonical.clone(),
                });
            };
            insert_explicit(&mut slots, alias.clone(), target_of(item))?;
        }
        for item in &self.items {
            let target = target_of(item);
            for alias in automatic_names(item) {
                insert_auto(&mut slots, alias, target.clone());
            }
        }

        let mut drafts = Vec::with_capacity(slots.len());
        for (name, slot) in slots {
            drafts.push(match slot {
                Slot::Explicit(target) | Slot::Auto(target) => EntryDraft {
                    name,
                    blob: target.blob,
                    canonical: target.canonical,
                    provider: target.provider,
                    kind: target.kind,
                    candidates: Vec::new(),
                },
                Slot::Ambiguous(candidates) => EntryDraft {
                    name,
                    blob: 0,
                    canonical: String::new(),
                    provider: String::new(),
                    kind: String::new(),
                    candidates,
                },
            });
        }
        Ok(
            EmbeddedIcons::from_drafts(self.blobs, drafts).unwrap_or_else(|err| {
                panic!("uiicons: internal error while finishing an icon pack: {err}")
            }),
        )
    }

    fn intern(&mut self, svg: &[u8]) -> u32 {
        let hash = fnv1a(svg);
        if let Some(ids) = self.blob_index.get(&hash) {
            for id in ids {
                if self.blobs[*id as usize] == svg {
                    return *id;
                }
            }
        }
        let id = u32::try_from(self.blobs.len()).expect("more than u32::MAX icons");
        self.blobs.push(svg.to_vec());
        self.blob_index.entry(hash).or_default().push(id);
        id
    }
}

fn target_of(item: &Item) -> Target {
    Target {
        blob: item.blob,
        canonical: item.key.clone(),
        provider: item.provider.clone(),
        kind: item.kind.clone(),
    }
}

fn automatic_names(item: &Item) -> Vec<String> {
    let mut names = Vec::new();
    if !item.provider.is_empty() {
        names.push(format!("{}:{}", item.provider, item.key));
        if !item.icon.eq_ignore_ascii_case(&item.key) {
            names.push(format!("{}:{}", item.provider, item.icon));
        }
        names.push(format!("{}:{}:{}", item.provider, item.kind, item.icon));
    }
    if !item.icon.eq_ignore_ascii_case(&item.key) {
        names.push(item.icon.clone());
    }
    names.extend(item.auto_aliases.iter().cloned());
    names
}

fn insert_explicit(
    slots: &mut BTreeMap<String, Slot>,
    name: String,
    target: Target,
) -> Result<(), PackError> {
    match slots.get(&name) {
        None => {
            slots.insert(name, Slot::Explicit(target));
            Ok(())
        }
        Some(Slot::Explicit(old)) if old.blob == target.blob => Ok(()),
        Some(Slot::Explicit(old)) => Err(PackError::AliasCollision {
            alias: name,
            existing: old.canonical.clone(),
            new_name: target.canonical,
        }),
        Some(Slot::Auto(_) | Slot::Ambiguous(_)) => {
            slots.insert(name, Slot::Explicit(target));
            Ok(())
        }
    }
}

fn insert_auto(slots: &mut BTreeMap<String, Slot>, name: String, target: Target) {
    let Ok(name) = normalize_owned(&name) else {
        return;
    };
    match slots.get(&name) {
        None => {
            slots.insert(name, Slot::Auto(target));
        }
        Some(Slot::Explicit(_)) => {}
        Some(Slot::Auto(old)) if old.blob == target.blob => {}
        Some(Slot::Auto(old)) => {
            let mut candidates = vec![old.canonical.clone(), target.canonical.clone()];
            candidates.sort();
            candidates.dedup();
            slots.insert(name, Slot::Ambiguous(candidates));
        }
        Some(Slot::Ambiguous(existing)) => {
            let mut candidates = existing.clone();
            if !candidates
                .iter()
                .any(|candidate| candidate == &target.canonical)
            {
                candidates.push(target.canonical);
                candidates.sort();
            }
            slots.insert(name, Slot::Ambiguous(candidates));
        }
    }
}

fn normalize_provider_label(provider: &str) -> Result<String, PackError> {
    let trimmed = provider.trim();
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    if trimmed.contains(':') || trimmed.contains('/') || trimmed.chars().any(|c| c.is_control()) {
        return Err(PackError::InvalidProvider {
            provider: trimmed.to_string(),
        });
    }
    Ok(trimmed.to_ascii_lowercase())
}

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::LookupError;

    const HOME: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" id="home"></svg>"#;
    const GEAR: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" id="gear"></svg>"#;

    fn add(
        pack: &mut IconPackBuilder,
        key: &str,
        svg: &'static [u8],
        provider: &str,
        icon: &str,
        aliases: &'static [&'static str],
        autos: &'static [&'static str],
    ) {
        pack.add(IconSpec {
            key,
            svg,
            provider,
            kind: "default",
            icon,
            aliases,
            auto_aliases: autos,
        })
        .unwrap();
    }

    #[test]
    fn aliases_share_one_payload() {
        let mut pack = IconPackBuilder::new();
        add(
            &mut pack,
            "home",
            HOME,
            "lucide",
            "house",
            &["house-home"],
            &["house"],
        );
        let icons = pack.finish().unwrap();
        assert_eq!(icons.len(), 1);
        assert_eq!(icons.icon_count(), 1);
        assert!(icons.name_count() > 1);
        let a = icons.get("home").unwrap();
        let b = icons.get("HOUSE-HOME").unwrap();
        let c = icons.get("lucide:house").unwrap();
        let d = icons.get("lucide:default:house").unwrap();
        assert!(std::ptr::eq(a, b) && std::ptr::eq(b, c) && std::ptr::eq(c, d));
        assert_eq!(icons.canonical_name("lucide:home"), Some("home"));
        assert!(icons.aliases_of("home").any(|name| name == "house-home"));
    }

    #[test]
    fn identical_bytes_are_not_stored_twice() {
        let mut pack = IconPackBuilder::new();
        add(&mut pack, "home", HOME, "lucide", "house", &[], &[]);
        add(&mut pack, "start", HOME, "tabler", "home", &[], &[]);
        let icons = pack.finish().unwrap();
        assert_eq!(icons.len(), 2);
        assert_eq!(icons.icon_count(), 1);
        assert!(std::ptr::eq(
            icons.get("home").unwrap(),
            icons.get("start").unwrap()
        ));
    }

    #[test]
    fn explicit_alias_collision_is_an_error() {
        let mut pack = IconPackBuilder::new();
        add(&mut pack, "home", HOME, "lucide", "house", &[], &[]);
        add(
            &mut pack,
            "gear",
            GEAR,
            "lucide",
            "settings",
            &["home"],
            &[],
        );
        let err = pack.finish().unwrap_err();
        assert!(matches!(err, PackError::AliasCollision { .. }), "{err}");
    }

    #[test]
    fn automatic_collision_is_ambiguous_and_qualified_names_work() {
        let mut pack = IconPackBuilder::new();
        add(&mut pack, "h1", HOME, "heroicons", "home", &[], &["home"]);
        add(&mut pack, "h2", GEAR, "lucide", "house", &[], &["home"]);
        let icons = pack.finish().unwrap();
        assert!(icons.get("home").is_none());
        match icons.try_get("home") {
            Err(LookupError::Ambiguous { candidates, .. }) => {
                assert_eq!(candidates, vec!["h1".to_string(), "h2".to_string()]);
            }
            other => panic!("expected ambiguous, got {other:?}"),
        }
        assert!(std::ptr::eq(
            icons.get("heroicons:home").unwrap(),
            icons.get("h1").unwrap()
        ));
        assert!(icons.get("lucide:house").is_some());
        assert!(icons.get("heroicons:default:home").is_some());
    }

    #[test]
    fn explicit_name_wins_over_automatic_alias() {
        let mut pack = IconPackBuilder::new();
        add(&mut pack, "home", HOME, "tabler", "home", &[], &[]);
        add(&mut pack, "house", GEAR, "lucide", "house", &[], &["home"]);
        let icons = pack.finish().unwrap();
        assert!(std::ptr::eq(
            icons.get("home").unwrap(),
            icons.get("tabler:home").unwrap()
        ));
        assert!(icons.get("lucide:house").is_some());
        assert!(icons.ambiguous_names().next().is_none());
    }

    #[test]
    fn global_alias_and_unknown_target() {
        let mut pack = IconPackBuilder::new();
        add(&mut pack, "home", HOME, "", "house", &[], &[]);
        pack.add_global_alias("house", "home").unwrap();
        let icons = pack.finish().unwrap();
        assert!(icons.get("house").is_some());
        assert!(icons.get("missing").is_none());

        let mut pack = IconPackBuilder::new();
        add(&mut pack, "home", HOME, "", "house", &[], &[]);
        pack.add_global_alias("house", "nope").unwrap();
        assert!(matches!(
            pack.finish().unwrap_err(),
            PackError::UnknownAliasTarget { .. }
        ));
    }

    #[test]
    fn rejects_bad_inputs() {
        let mut pack = IconPackBuilder::new();
        assert!(matches!(
            pack.add(IconSpec {
                key: "   ",
                svg: HOME,
                provider: "lucide",
                kind: "default",
                icon: "house",
                aliases: &[],
                auto_aliases: &[],
            }),
            Err(PackError::EmptyName)
        ));
        assert!(matches!(
            pack.add(IconSpec {
                key: "home",
                svg: b"",
                provider: "lucide",
                kind: "default",
                icon: "house",
                aliases: &[],
                auto_aliases: &[],
            }),
            Err(PackError::EmptySvg)
        ));
        assert!(matches!(
            pack.add(IconSpec {
                key: "home",
                svg: b"<html></html>",
                provider: "lucide",
                kind: "default",
                icon: "house",
                aliases: &[],
                auto_aliases: &[],
            }),
            Err(PackError::InvalidSvg)
        ));
        assert!(matches!(
            pack.add(IconSpec {
                key: "home",
                svg: HOME,
                provider: "bad:id",
                kind: "default",
                icon: "house",
                aliases: &[],
                auto_aliases: &[],
            }),
            Err(PackError::InvalidProvider { .. })
        ));
    }

    #[test]
    fn roundtrip_preserves_aliases() {
        let mut pack = IconPackBuilder::new();
        add(&mut pack, "home", HOME, "lucide", "house", &["start"], &[]);
        let icons = pack.finish().unwrap();
        let bytes = icons.to_bytes().unwrap();
        let loaded = EmbeddedIcons::try_load(&bytes).unwrap();
        assert_eq!(icons, loaded);
        assert!(std::ptr::eq(
            loaded.get("home").unwrap(),
            loaded.get("start").unwrap()
        ));
        assert!(matches!(loaded.try_get(""), Err(LookupError::EmptyName)));
        assert!(matches!(
            loaded.try_get("nope"),
            Err(LookupError::NotFound { .. })
        ));
    }

    #[test]
    fn version_is_unchanged() {
        assert_eq!(env!("CARGO_PKG_VERSION"), "0.1.6");
    }
}
