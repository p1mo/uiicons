//! Icon name normalization shared by packing and lookup.

use std::borrow::Cow;

use crate::error::{LookupError, PackError};

/// Maximum accepted SVG payload. Keeps a hostile cache or download from exhausting memory.
pub(crate) const MAX_SVG_BYTES: usize = 2 * 1024 * 1024;

/// Normalize a lookup key.
///
/// Rules:
/// - leading and trailing whitespace is removed
/// - the remaining text is lowercased
/// - an empty result is rejected
/// - ASCII control characters are rejected
///
/// Slashes and colons are preserved, so `google:sharp:action/home` stays distinguishable.
pub fn normalize_name(input: &str) -> Result<Cow<'_, str>, NameReject> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(NameReject::Empty);
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(NameReject::Invalid);
    }
    if trimmed.chars().all(|c| !c.is_uppercase()) {
        if trimmed.len() == input.len() {
            Ok(Cow::Borrowed(trimmed))
        } else {
            Ok(Cow::Owned(trimmed.to_string()))
        }
    } else {
        Ok(Cow::Owned(trimmed.to_lowercase()))
    }
}

pub(crate) fn normalize_owned(input: &str) -> Result<String, PackError> {
    match normalize_name(input) {
        Ok(name) => Ok(name.into_owned()),
        Err(NameReject::Empty) => Err(PackError::EmptyName),
        Err(NameReject::Invalid) => Err(PackError::InvalidName {
            name: input.trim().to_string(),
        }),
    }
}

pub(crate) fn normalize_lookup(input: &str) -> Result<Cow<'_, str>, LookupError> {
    match normalize_name(input) {
        Ok(name) => Ok(name),
        Err(NameReject::Empty) => Err(LookupError::EmptyName),
        Err(NameReject::Invalid) => Err(LookupError::InvalidName {
            name: input.trim().to_string(),
        }),
    }
}

/// Why [`normalize_name`] rejected an input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameReject {
    Empty,
    Invalid,
}

pub(crate) fn contains_svg_tag(bytes: &[u8]) -> bool {
    const NEEDLE: &[u8] = b"<svg";
    bytes
        .windows(NEEDLE.len())
        .any(|window| window.eq_ignore_ascii_case(NEEDLE))
}

pub(crate) fn validate_svg(bytes: &[u8]) -> Result<(), PackError> {
    if bytes.is_empty() {
        return Err(PackError::EmptySvg);
    }
    if bytes.len() > MAX_SVG_BYTES {
        return Err(PackError::SvgTooLarge {
            len: bytes.len(),
            max: MAX_SVG_BYTES,
        });
    }
    if !contains_svg_tag(bytes) {
        return Err(PackError::InvalidSvg);
    }
    Ok(())
}

/// Provider ids used in qualified names are ASCII, lowercase, and have no separators.
pub(crate) fn normalize_provider_id(input: &str) -> String {
    input
        .trim()
        .chars()
        .filter(|c| *c != '-' && *c != '_' && !c.is_whitespace())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trims_and_lowercases() {
        assert_eq!(normalize_name("  Home ").unwrap(), "home");
        assert_eq!(normalize_name("lucide:House").unwrap(), "lucide:house");
        assert_eq!(
            normalize_name("google:sharp:action/Home").unwrap(),
            "google:sharp:action/home"
        );
    }

    #[test]
    fn rejects_empty_and_controls() {
        assert_eq!(normalize_name("   ").unwrap_err(), NameReject::Empty);
        assert_eq!(normalize_name("a\nb").unwrap_err(), NameReject::Invalid);
    }

    #[test]
    fn provider_ids_drop_separators() {
        assert_eq!(normalize_provider_id("Simple-Icons"), "simpleicons");
        assert_eq!(normalize_provider_id(" material_design "), "materialdesign");
    }
}
