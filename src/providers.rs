//! Built-in icon providers.
//!
//! Adding a provider is a data change: append one [`provider!`] entry and
//! extend the tests. No network code or GitHub API calls live in this module.
//! Icon files are not bundled; [`crate::update`] downloads only the icons a
//! project selects, and only when that command is run explicitly.

use crate::names::normalize_provider_id;

/// How an icon name in `uiicons.json` maps onto files in the upstream repo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameShape {
    /// A single path segment, such as `house` or `arrow-left`.
    Stem,
    /// Exactly one slash: `category/name`, such as `action/home` or
    /// `Buildings/home-line`.
    Category,
}

/// Optional metadata downloaded next to an SVG during an explicit update.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Metadata {
    /// No sidecar.
    None,
    /// A sibling `.json` file with an `aliases` array (used by Lucide).
    JsonSidecar,
}

/// One style (or size) of a provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind {
    /// Stable kind id. `"default"` is used when `uiicons.json` omits `kind`.
    pub id: &'static str,
    /// Relative path inside the upstream repository.
    ///
    /// `[NAME]` is the final path segment of the icon. `[SUB]` is the category
    /// plus a trailing slash, or empty when the icon has no category.
    pub template: &'static str,
}

/// A source of SVG icons.
///
/// The crate does not vendor the SVGs. `owner`, `repo`, and `branch` are used
/// only by the explicit update command.
#[derive(Debug, Clone, Copy)]
pub struct Provider {
    /// Accepted config names. The first entry is the canonical id used in
    /// qualified names (`lucide:house`). Matching ignores `-`, `_`, and case.
    pub ids: &'static [&'static str],
    pub title: &'static str,
    pub website: &'static str,
    pub owner: &'static str,
    pub repo: &'static str,
    pub branch: &'static str,
    /// SPDX id, or a short custom license name.
    pub license: &'static str,
    pub license_url: &'static str,
    /// What a downstream project should know before shipping the SVGs.
    pub attribution: &'static str,
    pub shape: NameShape,
    pub metadata: Metadata,
    pub kinds: &'static [Kind],
    /// `(requested name, upstream file stem)`.
    ///
    /// Used when a common name is not the upstream filename. Lucide's `home`
    /// is a deprecated alias of the file `house.svg`.
    pub file_aliases: &'static [(&'static str, &'static str)],
}

impl Provider {
    /// Canonical id, for example `lucide` or `simpleicons`.
    #[must_use]
    pub fn id(&self) -> &'static str {
        self.ids[0]
    }

    /// `https://github.com/{owner}/{repo}`.
    #[must_use]
    pub fn repository(&self) -> String {
        format!("https://github.com/{}/{}", self.owner, self.repo)
    }

    /// Find a kind by id. The comparison is case-insensitive.
    #[must_use]
    pub fn kind(&self, id: &str) -> Option<&Kind> {
        let id = id.trim();
        self.kinds
            .iter()
            .find(|kind| kind.id.eq_ignore_ascii_case(id))
    }

    /// Upstream stem for a requested icon name, if a built-in file alias exists.
    #[must_use]
    pub fn file_alias(&self, icon: &str) -> Option<&'static str> {
        let icon = icon.trim();
        self.file_aliases
            .iter()
            .find(|(alias, _)| alias.eq_ignore_ascii_case(icon))
            .map(|(_, stem)| *stem)
    }
}

/// Every built-in provider, in canonical-id order.
#[must_use]
pub fn all() -> &'static [Provider] {
    PROVIDERS
}

/// Resolve a config `source` string to a provider.
///
/// `simple-icons`, `simple_icons`, and `SimpleIcons` all match `simpleicons`.
#[must_use]
pub fn get(name: &str) -> Option<&'static Provider> {
    let wanted = normalize_provider_id(name);
    if wanted.is_empty() {
        return None;
    }
    PROVIDERS.iter().find(|provider| {
        provider
            .ids
            .iter()
            .any(|id| normalize_provider_id(id) == wanted)
    })
}

/// Canonical ids, for error messages.
#[must_use]
pub fn canonical_ids() -> &'static [&'static str] {
    CANONICAL_IDS
}

/// Why a provider-relative path was rejected.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PathError {
    #[error("provider `{provider}` has no kind `{kind}` (known: {known})")]
    UnknownKind {
        provider: String,
        kind: String,
        known: String,
    },
    #[error("{provider} icon `{icon}` must be `category/name` (for example `{example}`)")]
    CategoryRequired {
        provider: String,
        icon: String,
        example: &'static str,
    },
    #[error("{provider} icon `{icon}` must be a single name with no '/'")]
    StemRequired { provider: String, icon: String },
    #[error("icon path `{path}` escapes the provider repository")]
    Unsafe { path: String },
}

/// Relative path of `icon` in `kind`, applying built-in file aliases.
///
/// # Errors
///
/// Returns [`PathError`] when the kind is unknown or the icon name does not
/// match the provider's shape.
pub fn icon_path(provider: &Provider, kind: &str, icon: &str) -> Result<String, PathError> {
    let stem = provider.file_alias(icon).unwrap_or(icon.trim());
    icon_path_exact(provider, kind, stem)
}

/// Like [`icon_path`], but does not apply file aliases.
///
/// # Errors
///
/// See [`icon_path`].
pub fn icon_path_exact(provider: &Provider, kind: &str, icon: &str) -> Result<String, PathError> {
    let kind_id = {
        let trimmed = kind.trim();
        if trimmed.is_empty() {
            "default"
        } else {
            trimmed
        }
    };
    let kind = provider
        .kind(kind_id)
        .ok_or_else(|| PathError::UnknownKind {
            provider: provider.id().to_string(),
            kind: kind_id.to_string(),
            known: provider
                .kinds
                .iter()
                .map(|item| item.id)
                .collect::<Vec<_>>()
                .join(", "),
        })?;
    let icon = icon.trim();
    validate_shape(provider, icon)?;
    let (sub, name) = split_icon(icon);
    let path = kind.template.replace("[SUB]", &sub).replace("[NAME]", name);
    validate_relative(provider, &path)?;
    Ok(path)
}

fn validate_shape(provider: &Provider, icon: &str) -> Result<(), PathError> {
    if icon.is_empty()
        || icon.contains('\0')
        || icon == "."
        || icon == ".."
        || icon
            .split(['/', '\\'])
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(PathError::Unsafe {
            path: icon.to_string(),
        });
    }
    match provider.shape {
        NameShape::Stem => {
            if icon.contains('/') || icon.contains('\\') {
                return Err(PathError::StemRequired {
                    provider: provider.id().to_string(),
                    icon: icon.to_string(),
                });
            }
        }
        NameShape::Category => {
            let Some((category, name)) = icon.split_once('/') else {
                return Err(PathError::CategoryRequired {
                    provider: provider.id().to_string(),
                    icon: icon.to_string(),
                    example: category_example(provider.id()),
                });
            };
            if category.is_empty()
                || name.is_empty()
                || name.contains('/')
                || category.contains('\\')
                || name.contains('\\')
            {
                return Err(PathError::CategoryRequired {
                    provider: provider.id().to_string(),
                    icon: icon.to_string(),
                    example: category_example(provider.id()),
                });
            }
        }
    }
    Ok(())
}

fn category_example(id: &str) -> &'static str {
    match id {
        "remixicon" => "Buildings/home-line",
        _ => "action/home",
    }
}

fn split_icon(icon: &str) -> (String, &str) {
    match icon.rsplit_once('/') {
        Some((category, name)) => (format!("{category}/"), name),
        None => (String::new(), icon),
    }
}

fn validate_relative(provider: &Provider, path: &str) -> Result<(), PathError> {
    let unsafe_path = path.is_empty()
        || path.starts_with('/')
        || path.contains('\\')
        || path.contains("//")
        || path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
        || path.contains('[')
        || path.contains(']');
    if unsafe_path {
        return Err(PathError::Unsafe {
            path: format!("{}:{path}", provider.id()),
        });
    }
    Ok(())
}

macro_rules! provider {
    (
        ids: [$($id:literal),+ $(,)?],
        title: $title:literal,
        website: $website:literal,
        owner: $owner:literal,
        repo: $repo:literal,
        branch: $branch:literal,
        license: $license:literal,
        license_url: $license_url:literal,
        attribution: $attr:literal,
        shape: $shape:expr,
        metadata: $meta:expr,
        kinds: [$(($kid:literal, $ktpl:literal)),+ $(,)?],
        file_aliases: [$($alias:literal => $stem:literal),* $(,)?],
    ) => {
        Provider {
            ids: &[$($id),+],
            title: $title,
            website: $website,
            owner: $owner,
            repo: $repo,
            branch: $branch,
            license: $license,
            license_url: $license_url,
            attribution: $attr,
            shape: $shape,
            metadata: $meta,
            kinds: &[
                $(Kind { id: $kid, template: $ktpl }),+
            ],
            file_aliases: &[$(($alias, $stem)),*],
        }
    };
}

static PROVIDERS: &[Provider] = &[
    provider! {
        ids: ["bootstrap"],
        title: "Bootstrap Icons",
        website: "https://icons.getbootstrap.com",
        owner: "twbs",
        repo: "icons",
        branch: "main",
        license: "MIT",
        license_url: "https://github.com/twbs/icons/blob/main/LICENSE",
        attribution: "MIT. Keep the Bootstrap Authors copyright notice when redistributing the SVG files.",
        shape: NameShape::Stem,
        metadata: Metadata::None,
        kinds: [
            ("default", "icons/[NAME].svg"),
            ("filled", "icons/[NAME]-fill.svg"),
        ],
        file_aliases: [],
    },
    provider! {
        ids: ["devicons", "devicon"],
        title: "Devicon",
        website: "https://devicon.dev",
        owner: "devicons",
        repo: "devicon",
        branch: "master",
        license: "MIT",
        license_url: "https://github.com/devicons/devicon/blob/master/LICENSE",
        attribution: "MIT. Not every icon has every variant; `plain` and wordmarks are absent for some brands.",
        shape: NameShape::Stem,
        metadata: Metadata::None,
        kinds: [
            ("default", "icons/[NAME]/[NAME]-original.svg"),
            ("original", "icons/[NAME]/[NAME]-original.svg"),
            ("line", "icons/[NAME]/[NAME]-line.svg"),
            ("plain", "icons/[NAME]/[NAME]-plain.svg"),
            ("original-wordmark", "icons/[NAME]/[NAME]-original-wordmark.svg"),
            ("plain-wordmark", "icons/[NAME]/[NAME]-plain-wordmark.svg"),
            ("line-wordmark", "icons/[NAME]/[NAME]-line-wordmark.svg"),
        ],
        file_aliases: [],
    },
    provider! {
        ids: ["feather", "feathericons"],
        title: "Feather",
        website: "https://feathericons.com",
        owner: "feathericons",
        repo: "feather",
        branch: "main",
        license: "MIT",
        license_url: "https://github.com/feathericons/feather/blob/main/LICENSE",
        attribution: "MIT, copyright Cole Bemis. Feather has one style; the `filled` kind is the same file and exists so older configs keep working.",
        shape: NameShape::Stem,
        metadata: Metadata::None,
        kinds: [
            ("default", "icons/[NAME].svg"),
            ("filled", "icons/[NAME].svg"),
        ],
        file_aliases: [],
    },
    provider! {
        ids: ["google", "mdi", "material", "materialdesignicons", "materialicons"],
        title: "Material Design Icons",
        website: "https://fonts.google.com/icons",
        owner: "google",
        repo: "material-design-icons",
        branch: "master",
        license: "Apache-2.0",
        license_url: "https://github.com/google/material-design-icons/blob/master/LICENSE",
        attribution: "Apache-2.0. Icon names must include the category, for example `action/home`.",
        shape: NameShape::Category,
        metadata: Metadata::None,
        kinds: [
            ("default", "src/[SUB][NAME]/materialicons/24px.svg"),
            ("filled", "src/[SUB][NAME]/materialicons/24px.svg"),
            ("outlined", "src/[SUB][NAME]/materialiconsoutlined/24px.svg"),
            ("round", "src/[SUB][NAME]/materialiconsround/24px.svg"),
            ("sharp", "src/[SUB][NAME]/materialiconssharp/24px.svg"),
            ("twotone", "src/[SUB][NAME]/materialiconstwotone/24px.svg"),
        ],
        file_aliases: [],
    },
    provider! {
        ids: ["heroicons", "heroicon"],
        title: "Heroicons",
        website: "https://heroicons.com",
        owner: "tailwindlabs",
        repo: "heroicons",
        branch: "master",
        license: "MIT",
        license_url: "https://github.com/tailwindlabs/heroicons/blob/master/LICENSE",
        attribution: "MIT, copyright Tailwind Labs, Inc.",
        shape: NameShape::Stem,
        metadata: Metadata::None,
        kinds: [
            ("default", "src/24/outline/[NAME].svg"),
            ("outline", "src/24/outline/[NAME].svg"),
            ("solid", "src/24/solid/[NAME].svg"),
            ("mini", "src/20/solid/[NAME].svg"),
            ("micro", "src/16/solid/[NAME].svg"),
        ],
        file_aliases: [],
    },
    provider! {
        ids: ["iconoir"],
        title: "Iconoir",
        website: "https://iconoir.com",
        owner: "iconoir-icons",
        repo: "iconoir",
        branch: "main",
        license: "MIT",
        license_url: "https://github.com/iconoir-icons/iconoir/blob/main/LICENSE",
        attribution: "MIT, copyright Luca Burgio. Not every regular icon has a solid twin.",
        shape: NameShape::Stem,
        metadata: Metadata::None,
        kinds: [
            ("default", "icons/regular/[NAME].svg"),
            ("regular", "icons/regular/[NAME].svg"),
            ("solid", "icons/solid/[NAME].svg"),
        ],
        file_aliases: [],
    },
    provider! {
        ids: ["ionicons", "ionicon"],
        title: "Ionicons",
        website: "https://ionicons.com",
        owner: "ionic-team",
        repo: "ionicons",
        branch: "main",
        license: "MIT",
        license_url: "https://github.com/ionic-team/ionicons/blob/main/LICENSE",
        attribution: "MIT, copyright Ionic. `kind` selects the suffix (`home` + `outline` → `home-outline.svg`). Do not put the suffix in the icon name as well.",
        shape: NameShape::Stem,
        metadata: Metadata::None,
        kinds: [
            ("default", "src/svg/[NAME].svg"),
            ("filled", "src/svg/[NAME].svg"),
            ("outline", "src/svg/[NAME]-outline.svg"),
            ("sharp", "src/svg/[NAME]-sharp.svg"),
        ],
        file_aliases: [],
    },
    provider! {
        ids: ["lucide", "lucideicons"],
        title: "Lucide",
        website: "https://lucide.dev",
        owner: "lucide-icons",
        repo: "lucide",
        branch: "main",
        license: "ISC",
        license_url: "https://github.com/lucide-icons/lucide/blob/main/LICENSE",
        attribution: "ISC, copyright Lucide Icons and Contributors. Icons inherited from Feather are also under MIT; keep both notices when redistributing those files. The update command reads Lucide's per-icon JSON aliases.",
        shape: NameShape::Stem,
        metadata: Metadata::JsonSidecar,
        kinds: [
            ("default", "icons/[NAME].svg"),
        ],
        file_aliases: ["home" => "house"],
    },
    provider! {
        ids: ["phosphor", "phosphoricons"],
        title: "Phosphor",
        website: "https://phosphoricons.com",
        owner: "phosphor-icons",
        repo: "core",
        branch: "main",
        license: "MIT",
        license_url: "https://github.com/phosphor-icons/core/blob/main/LICENSE",
        attribution: "MIT, copyright Phosphor Icons. Weights are kinds: thin, light, regular, bold, fill, duotone.",
        shape: NameShape::Stem,
        metadata: Metadata::None,
        kinds: [
            ("default", "assets/regular/[NAME].svg"),
            ("regular", "assets/regular/[NAME].svg"),
            ("thin", "assets/thin/[NAME]-thin.svg"),
            ("light", "assets/light/[NAME]-light.svg"),
            ("bold", "assets/bold/[NAME]-bold.svg"),
            ("fill", "assets/fill/[NAME]-fill.svg"),
            ("filled", "assets/fill/[NAME]-fill.svg"),
            ("duotone", "assets/duotone/[NAME]-duotone.svg"),
        ],
        file_aliases: ["home" => "house"],
    },
    provider! {
        ids: ["radix", "radixicons", "radixui"],
        title: "Radix Icons",
        website: "https://www.radix-ui.com/icons",
        owner: "radix-ui",
        repo: "icons",
        branch: "main",
        license: "MIT",
        license_url: "https://github.com/radix-ui/icons/blob/main/LICENSE",
        attribution: "MIT, copyright WorkOS. Icons are 15×15 and use kebab-case file names.",
        shape: NameShape::Stem,
        metadata: Metadata::None,
        kinds: [
            ("default", "packages/radix-icons/icons/[NAME].svg"),
        ],
        file_aliases: [],
    },
    provider! {
        ids: ["remixicon", "remixicons", "remix"],
        title: "Remix Icon",
        website: "https://remixicon.com",
        owner: "Remix-Design",
        repo: "RemixIcon",
        branch: "master",
        license: "LicenseRef-Remix-Icon-1.0",
        license_url: "https://github.com/Remix-Design/RemixIcon/blob/master/License",
        attribution: "Remix Icon License 1.0. Use inside apps is allowed. Do not resell the icons as a standalone pack or use one as a logo. Names are `Category/icon-name`, for example `Buildings/home-line`.",
        shape: NameShape::Category,
        metadata: Metadata::None,
        kinds: [
            ("default", "icons/[SUB][NAME].svg"),
        ],
        file_aliases: [],
    },
    provider! {
        ids: ["simpleicons", "simpleicon"],
        title: "Simple Icons",
        website: "https://simpleicons.org",
        owner: "simple-icons",
        repo: "simple-icons",
        branch: "develop",
        license: "CC0-1.0",
        license_url: "https://github.com/simple-icons/simple-icons/blob/develop/LICENSE.md",
        attribution: "CC0 for the SVG files. The marks are still trademarks of their owners; do not imply endorsement.",
        shape: NameShape::Stem,
        metadata: Metadata::None,
        kinds: [
            ("default", "icons/[NAME].svg"),
        ],
        file_aliases: [],
    },
    provider! {
        ids: ["tabler", "tablericons"],
        title: "Tabler Icons",
        website: "https://tabler.io/icons",
        owner: "tabler",
        repo: "tabler-icons",
        branch: "main",
        license: "MIT",
        license_url: "https://github.com/tabler/tabler-icons/blob/main/LICENSE",
        attribution: "MIT, copyright Paweł Kuna. The filled set is a subset of the outline set.",
        shape: NameShape::Stem,
        metadata: Metadata::None,
        kinds: [
            ("default", "icons/outline/[NAME].svg"),
            ("outline", "icons/outline/[NAME].svg"),
            ("filled", "icons/filled/[NAME].svg"),
        ],
        file_aliases: [],
    },
    provider! {
        ids: ["thesvg"],
        title: "thesvg",
        website: "https://thesvg.org",
        owner: "glincker",
        repo: "thesvg",
        branch: "main",
        license: "MIT OR LicenseRef-thesvg-ui-icons",
        license_url: "https://github.com/glincker/thesvg/blob/main/LICENSING.md",
        attribution: "Brand SVGs under `public/icons` are per-icon (often MIT) and remain subject to trademark rules. thesvg UI icons use a separate license that requires credit when republished as a collection. This crate does not bundle them; only icons you explicitly update are copied into your cache.",
        shape: NameShape::Stem,
        metadata: Metadata::None,
        kinds: [
            ("default", "public/icons/[NAME]/default.svg"),
            ("color", "public/icons/[NAME]/default.svg"),
            ("dark", "public/icons/[NAME]/dark.svg"),
            ("light", "public/icons/[NAME]/light.svg"),
            ("mono", "public/icons/[NAME]/mono.svg"),
        ],
        file_aliases: [],
    },
];

static CANONICAL_IDS: &[&str] = &[
    "bootstrap",
    "devicons",
    "feather",
    "google",
    "heroicons",
    "iconoir",
    "ionicons",
    "lucide",
    "phosphor",
    "radix",
    "remixicon",
    "simpleicons",
    "tabler",
    "thesvg",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_ordered() {
        let mut seen = std::collections::BTreeSet::new();
        let mut last = "";
        assert_eq!(all().len(), CANONICAL_IDS.len());
        for (provider, expected) in all().iter().zip(CANONICAL_IDS.iter()) {
            assert_eq!(provider.id(), *expected);
            assert!(provider.id() > last, "{} is out of order", provider.id());
            last = provider.id();
            assert!(provider.kind("default").is_some(), "{}", provider.id());
            assert!(!provider.owner.is_empty() && !provider.repo.is_empty());
            assert!(!provider.branch.is_empty());
            assert!(!provider.license.is_empty());
            for id in provider.ids {
                let normalized = normalize_provider_id(id);
                assert!(seen.insert(normalized.clone()), "duplicate id {id}");
                assert_eq!(get(id).map(Provider::id), Some(provider.id()));
            }
            for kind in provider.kinds {
                assert_eq!(kind.id, kind.id.to_ascii_lowercase());
                assert!(kind.template.contains("[NAME]"), "{}", kind.template);
                assert!(!kind.template.contains(".."));
            }
        }
    }

    #[test]
    fn aliases_and_separators_resolve() {
        assert_eq!(get("Simple-Icons").unwrap().id(), "simpleicons");
        assert_eq!(get("MDI").unwrap().id(), "google");
        assert_eq!(get("radix-ui").unwrap().id(), "radix");
        assert!(get("not-a-provider").is_none());
        assert!(get("   ").is_none());
    }

    #[test]
    fn paths_match_upstream_layouts() {
        let path = |id, kind, icon| icon_path(get(id).unwrap(), kind, icon).unwrap();
        assert_eq!(path("lucide", "default", "house"), "icons/house.svg");
        assert_eq!(path("lucide", "default", "home"), "icons/house.svg");
        assert_eq!(path("feather", "filled", "home"), "icons/home.svg");
        assert_eq!(path("heroicons", "micro", "home"), "src/16/solid/home.svg");
        assert_eq!(path("heroicons", "mini", "home"), "src/20/solid/home.svg");
        assert_eq!(path("heroicons", "solid", "home"), "src/24/solid/home.svg");
        assert_eq!(path("tabler", "filled", "home"), "icons/filled/home.svg");
        assert_eq!(
            path("phosphor", "bold", "home"),
            "assets/bold/house-bold.svg"
        );
        assert_eq!(
            path("phosphor", "fill", "house"),
            "assets/fill/house-fill.svg"
        );
        assert_eq!(path("bootstrap", "filled", "house"), "icons/house-fill.svg");
        assert_eq!(
            path("google", "sharp", "action/123"),
            "src/action/123/materialiconssharp/24px.svg"
        );
        assert_eq!(
            path("google", "default", "action/home"),
            "src/action/home/materialicons/24px.svg"
        );
        assert_eq!(path("devicons", "line", "rust"), "icons/rust/rust-line.svg");
        assert_eq!(
            path("devicons", "default", "javascript"),
            "icons/javascript/javascript-original.svg"
        );
        assert_eq!(
            path("remixicon", "default", "Buildings/home-line"),
            "icons/Buildings/home-line.svg"
        );
        assert_eq!(path("iconoir", "regular", "home"), "icons/regular/home.svg");
        assert_eq!(
            path("radix", "default", "home"),
            "packages/radix-icons/icons/home.svg"
        );
        assert_eq!(
            path("ionicons", "outline", "home"),
            "src/svg/home-outline.svg"
        );
        assert_eq!(path("thesvg", "mono", "rust"), "public/icons/rust/mono.svg");
        assert_eq!(path("simpleicons", "default", "rust"), "icons/rust.svg");
    }

    #[test]
    fn rejects_bad_names_and_unknown_kinds() {
        let google = get("google").unwrap();
        assert!(matches!(
            icon_path(google, "sharp", "home"),
            Err(PathError::CategoryRequired { .. })
        ));
        assert!(matches!(
            icon_path(google, "nope", "action/home"),
            Err(PathError::UnknownKind { .. })
        ));
        assert!(matches!(
            icon_path(google, "sharp", "action/../home"),
            Err(PathError::Unsafe { .. })
        ));
        let lucide = get("lucide").unwrap();
        assert!(matches!(
            icon_path(lucide, "default", "a/b"),
            Err(PathError::StemRequired { .. })
        ));
        assert!(matches!(
            icon_path(lucide, "default", ".."),
            Err(PathError::Unsafe { .. })
        ));
    }

    #[test]
    fn docs_list_every_provider() {
        let readme = include_str!("../README.md");
        let providers = include_str!("../docs/PROVIDERS.md");
        let licenses = include_str!("../LICENSES.md");
        for provider in all() {
            assert!(
                readme.contains(provider.id()),
                "README is missing {}",
                provider.id()
            );
            assert!(
                providers.contains(provider.id()),
                "docs/PROVIDERS.md is missing {}",
                provider.id()
            );
            assert!(
                licenses.contains(provider.license),
                "LICENSES.md is missing {} ({})",
                provider.id(),
                provider.license
            );
        }
    }
}
