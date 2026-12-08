//! Runtime icon pack. Names are a map onto shared SVG payloads.

use std::collections::HashMap;

use speedy::{Readable, Writable};

use crate::error::{Error, LookupError};
use crate::names::normalize_lookup;

/// One resolved icon.
///
/// `svg` points at the shared payload. Aliases of the same icon compare equal
/// with [`std::ptr::eq`].
#[derive(Debug, Clone, Copy)]
pub struct ResolvedIcon<'a> {
    /// The name that was requested, after normalization.
    pub name: &'a str,
    /// The configured icon key this name resolves to.
    pub canonical: &'a str,
    /// Canonical provider id, or empty for a pack built without a provider.
    pub provider: &'a str,
    /// Provider kind (`outline`, `fill`, `default`, ...).
    pub kind: &'a str,
    /// SVG document bytes. Not copied.
    pub svg: &'a [u8],
}

#[derive(Debug, Clone, Readable, Writable)]
struct StoredName {
    name: String,
    /// Index into `blobs`. Ignored when `candidates` is non-empty.
    blob: u32,
    canonical: String,
    provider: String,
    kind: String,
    /// Non-empty when automatic aliases disagreed. Sorted, deduplicated.
    candidates: Vec<String>,
}

#[derive(Readable, Writable)]
struct StoredPack {
    blobs: Vec<Vec<u8>>,
    entries: Vec<StoredName>,
}

/// Icons embedded in the binary, addressed by any of their names.
///
/// Payloads are stored once. Every alias, qualified name, and canonical key
/// points at a blob index, so looking up `home` and `lucide:house` does not
/// clone the SVG.
#[derive(Clone)]
pub struct EmbeddedIcons {
    blobs: Vec<Vec<u8>>,
    entries: Vec<StoredName>,
    index: HashMap<String, usize>,
}

impl std::fmt::Debug for EmbeddedIcons {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EmbeddedIcons")
            .field("icons", &self.len())
            .field("names", &self.name_count())
            .field("payloads", &self.icon_count())
            .finish()
    }
}

impl PartialEq for EmbeddedIcons {
    fn eq(&self, other: &Self) -> bool {
        self.blobs == other.blobs && self.entries_eq(other)
    }
}

impl Eq for EmbeddedIcons {}

impl EmbeddedIcons {
    fn entries_eq(&self, other: &Self) -> bool {
        if self.entries.len() != other.entries.len() {
            return false;
        }
        self.entries.iter().zip(&other.entries).all(|(a, b)| {
            a.name == b.name
                && a.blob == b.blob
                && a.canonical == b.canonical
                && a.provider == b.provider
                && a.kind == b.kind
                && a.candidates == b.candidates
        })
    }

    fn from_parts(blobs: Vec<Vec<u8>>, entries: Vec<StoredName>) -> Result<Self, Error> {
        let mut index = HashMap::with_capacity(entries.len());
        for (i, entry) in entries.iter().enumerate() {
            if index.insert(entry.name.clone(), i).is_some() {
                return Err(Error::Decode(format!(
                    "duplicate stored name `{}`",
                    entry.name
                )));
            }
            if entry.candidates.is_empty() && entry.blob as usize >= blobs.len() {
                return Err(Error::Decode(format!(
                    "name `{}` points outside the icon table",
                    entry.name
                )));
            }
        }
        Ok(Self {
            blobs,
            entries,
            index,
        })
    }

    /// Decode a pack produced by [`Self::to_bytes`] or the build script.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Decode`] when `bytes` is truncated or inconsistent.
    pub fn try_load(bytes: &[u8]) -> Result<Self, Error> {
        let stored =
            StoredPack::read_from_buffer(bytes).map_err(|err| Error::Decode(err.to_string()))?;
        Self::from_parts(stored.blobs, stored.entries)
    }

    /// Decode a pack, panicking with a build-script hint if the bytes are corrupt.
    ///
    /// The [`embedded_icons`] macro uses this so application code can stay
    /// fallible-free after a successful build. Prefer [`Self::try_load`] when
    /// the bytes come from anywhere else.
    ///
    /// [`embedded_icons`]: crate::embedded_icons
    #[must_use]
    pub fn load(bytes: &[u8]) -> Self {
        Self::try_load(bytes).unwrap_or_else(|err| {
            panic!(
                "uiicons: failed to load the embedded icon pack: {err}. Re-run the build script."
            )
        })
    }

    /// Serialize the pack. The format is an implementation detail.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Decode`] if the encoder fails.
    pub fn to_bytes(&self) -> Result<Vec<u8>, Error> {
        let stored = StoredPack {
            blobs: self.blobs.clone(),
            entries: self.entries.clone(),
        };
        stored
            .write_to_vec()
            .map_err(|err| Error::Decode(err.to_string()))
    }

    /// Number of configured icons (canonical keys), not counting aliases.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.candidates.is_empty() && entry.name == entry.canonical)
            .count()
    }

    /// `true` when the pack has no canonical icons.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Number of distinct SVG payloads. Aliases do not increase this.
    #[must_use]
    pub fn icon_count(&self) -> usize {
        self.blobs.len()
    }

    /// Number of names that resolve to an icon, including aliases.
    #[must_use]
    pub fn name_count(&self) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.candidates.is_empty())
            .count()
    }

    /// SVG bytes for `name`, or `None` when it is missing, empty, invalid, or ambiguous.
    ///
    /// Use [`Self::try_get`] when the caller needs to tell those cases apart.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.try_get(name).ok()
    }

    /// Compatibility alias of [`Self::get`].
    ///
    /// Older releases scanned the map linearly. The lookup is now a hash-map
    /// probe, which is faster and allocates nothing when `name` is already
    /// normalized.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<&[u8]> {
        self.get(name)
    }

    /// Compatibility alias of [`Self::get`].
    ///
    /// The previous implementation searched in parallel, which was slower than
    /// a map lookup and required a thread-pool dependency. The method remains
    /// so existing callers keep compiling.
    #[inline]
    #[must_use]
    pub fn par_find(&self, name: &str) -> Option<&[u8]> {
        self.get(name)
    }

    /// `true` when [`Self::try_get`] would succeed.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.try_get(name).is_ok()
    }

    /// Resolve `name` to SVG bytes.
    ///
    /// # Errors
    ///
    /// * [`LookupError::EmptyName`] if `name` is empty or whitespace
    /// * [`LookupError::InvalidName`] if `name` contains control characters
    /// * [`LookupError::NotFound`] if no icon or alias uses `name`
    /// * [`LookupError::Ambiguous`] if several different icons registered `name` automatically
    pub fn try_get(&self, name: &str) -> Result<&[u8], LookupError> {
        Ok(self.resolve(name)?.svg)
    }

    /// Resolve `name` to its canonical key, provider, kind, and shared bytes.
    ///
    /// # Errors
    ///
    /// See [`Self::try_get`].
    pub fn resolve(&self, name: &str) -> Result<ResolvedIcon<'_>, LookupError> {
        let key = normalize_lookup(name)?;
        let Some(slot) = self.index.get(key.as_ref()) else {
            return Err(LookupError::NotFound {
                name: key.into_owned(),
            });
        };
        let entry = &self.entries[*slot];
        if !entry.candidates.is_empty() {
            return Err(LookupError::Ambiguous {
                name: entry.name.clone(),
                candidates: entry.candidates.clone(),
            });
        }
        Ok(ResolvedIcon {
            name: entry.name.as_str(),
            canonical: entry.canonical.as_str(),
            provider: entry.provider.as_str(),
            kind: entry.kind.as_str(),
            svg: &self.blobs[entry.blob as usize],
        })
    }

    /// Canonical key for `name`, if the name resolves uniquely.
    #[must_use]
    pub fn canonical_name(&self, name: &str) -> Option<&str> {
        self.resolve(name).ok().map(|icon| icon.canonical)
    }

    /// Every name that resolves to `canonical`, including the key itself.
    ///
    /// The iterator is empty when `canonical` is not a configured icon key.
    pub fn aliases_of<'a>(&'a self, canonical: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        let wanted = normalize_lookup(canonical).ok();
        self.entries.iter().filter_map(move |entry| {
            if entry.candidates.is_empty()
                && wanted
                    .as_ref()
                    .is_some_and(|key| entry.canonical == key.as_ref())
            {
                Some(entry.name.as_str())
            } else {
                None
            }
        })
    }

    /// Names that automatic aliasing could not assign safely.
    pub fn ambiguous_names(&self) -> impl Iterator<Item = (&str, &[String])> {
        self.entries.iter().filter_map(|entry| {
            if entry.candidates.is_empty() {
                None
            } else {
                Some((entry.name.as_str(), entry.candidates.as_slice()))
            }
        })
    }

    /// Canonical keys in sorted order.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().filter_map(|entry| {
            if entry.candidates.is_empty() && entry.name == entry.canonical {
                Some(entry.name.as_str())
            } else {
                None
            }
        })
    }

    /// Every uniquely resolvable name and its shared SVG bytes, in name order.
    pub fn iter(&self) -> Iter<'_> {
        Iter {
            entries: &self.entries,
            blobs: &self.blobs,
            pos: 0,
        }
    }
}

/// Iterator yielded by [`EmbeddedIcons::iter`].
pub struct Iter<'a> {
    entries: &'a [StoredName],
    blobs: &'a [Vec<u8>],
    pos: usize,
}

impl<'a> Iterator for Iter<'a> {
    type Item = (&'a str, &'a [u8]);

    fn next(&mut self) -> Option<Self::Item> {
        while let Some(entry) = self.entries.get(self.pos) {
            self.pos += 1;
            if entry.candidates.is_empty() {
                return Some((entry.name.as_str(), &self.blobs[entry.blob as usize]));
            }
        }
        None
    }
}

impl<'a> IntoIterator for &'a EmbeddedIcons {
    type Item = (&'a str, &'a [u8]);
    type IntoIter = Iter<'a>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

pub(crate) struct EntryDraft {
    pub name: String,
    pub blob: u32,
    pub canonical: String,
    pub provider: String,
    pub kind: String,
    pub candidates: Vec<String>,
}

impl EmbeddedIcons {
    pub(crate) fn from_drafts(blobs: Vec<Vec<u8>>, drafts: Vec<EntryDraft>) -> Result<Self, Error> {
        let entries = drafts
            .into_iter()
            .map(|draft| StoredName {
                name: draft.name,
                blob: draft.blob,
                canonical: draft.canonical,
                provider: draft.provider,
                kind: draft.kind,
                candidates: draft.candidates,
            })
            .collect();
        Self::from_parts(blobs, entries)
    }
}
