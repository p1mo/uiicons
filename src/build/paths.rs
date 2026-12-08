use std::fs;
use std::path::{Component, Path, PathBuf};

use super::error::BuildError;

pub(crate) fn env_path(name: &'static str) -> Result<PathBuf, BuildError> {
    std::env::var(name)
        .map(PathBuf::from)
        .map_err(|source| BuildError::Env { name, source })
}

pub(crate) fn default_cache(manifest_dir: &Path) -> PathBuf {
    match std::env::var_os("UIICONS_CACHE_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => manifest_dir.join(".uiicons").join("cache"),
    }
}

pub(crate) fn default_config(manifest_dir: &Path) -> PathBuf {
    match std::env::var_os("UIICONS_CONFIG") {
        Some(path) => PathBuf::from(path),
        None => manifest_dir.join("uiicons.json"),
    }
}

/// JSON schema written next to the cache directory, not inside it.
///
/// `.uiicons/cache` → `.uiicons/uiicons.schema.json`. A custom
/// `UIICONS_CACHE_DIR` puts the file in that directory's parent.
pub(crate) fn schema_file(cache_dir: &Path) -> PathBuf {
    let parent = cache_dir
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty());
    parent.unwrap_or(cache_dir).join("uiicons.schema.json")
}

/// `$schema` value relative to the config file.
pub(crate) fn schema_pointer(config_path: &Path, cache_dir: &Path) -> String {
    let schema = schema_file(cache_dir);
    let base = config_path.parent().unwrap_or_else(|| Path::new("."));
    path_from(base, &schema).unwrap_or_else(|| schema.to_string_lossy().replace('\\', "/"))
}

fn path_from(base: &Path, target: &Path) -> Option<String> {
    let base: Vec<_> = base.components().collect();
    let target: Vec<_> = target.components().collect();
    if base.is_empty() {
        return None;
    }
    let mut shared = 0;
    while shared < base.len() && shared < target.len() && base[shared] == target[shared] {
        shared += 1;
    }
    let mut out = PathBuf::new();
    for _ in shared..base.len() {
        out.push("..");
    }
    for component in &target[shared..] {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => return None,
        }
    }
    if out.as_os_str().is_empty() {
        out.push("uiicons.schema.json");
    }
    Some(out.to_string_lossy().replace('\\', "/"))
}

/// Join `rel` onto `base`, rejecting absolute paths and `..`.
pub(crate) fn safe_join(base: &Path, rel: &str) -> Result<PathBuf, BuildError> {
    if rel.is_empty() || rel.contains('\0') {
        return Err(BuildError::UnsafePath(rel.to_string()));
    }
    let relative = Path::new(rel);
    if relative.is_absolute() {
        return Err(BuildError::UnsafePath(rel.to_string()));
    }
    let mut out = base.to_path_buf();
    for component in relative.components() {
        match component {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            _ => return Err(BuildError::UnsafePath(rel.to_string())),
        }
    }
    Ok(out)
}

pub(crate) fn write_if_changed(path: &Path, bytes: &[u8]) -> Result<(), BuildError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| BuildError::write(parent, source))?;
    }
    if path.is_file() {
        match fs::read(path) {
            Ok(existing) if existing == bytes => return Ok(()),
            Ok(_) => {}
            Err(source) if source.kind() == std::io::ErrorKind::NotFound => {}
            Err(source) => return Err(BuildError::read(path, source)),
        }
    }
    let tmp = temp_path(path);
    fs::write(&tmp, bytes).map_err(|source| BuildError::write(&tmp, source))?;
    fs::rename(&tmp, path).map_err(|source| BuildError::write(path, source))?;
    Ok(())
}

fn temp_path(path: &Path) -> PathBuf {
    let mut name = path
        .file_name()
        .map(|name| name.to_os_string())
        .unwrap_or_else(|| "uiicons".into());
    name.push(".partial");
    path.with_file_name(name)
}

pub(crate) fn read_to_string(path: &Path) -> Result<String, BuildError> {
    fs::read_to_string(path).map_err(|source| BuildError::read(path, source))
}

pub(crate) fn in_build_script() -> bool {
    std::env::var_os("OUT_DIR").is_some() && std::env::var_os("CARGO_MANIFEST_DIR").is_some()
}

pub(crate) fn cargo_instruction(instruction: &str) {
    if in_build_script() {
        println!("cargo:{instruction}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_join_rejects_escape() {
        let base = Path::new("/tmp/cache");
        assert!(safe_join(base, "lucide/icons/house.svg").is_ok());
        assert!(safe_join(base, "../secret").is_err());
        assert!(safe_join(base, "/etc/passwd").is_err());
        assert!(safe_join(base, "a/../../b").is_err());
    }

    #[test]
    fn write_if_changed_keeps_identical_bytes() {
        let dir =
            std::env::temp_dir().join(format!("uiicons-write-{}-{}", std::process::id(), unique()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("file.bin");
        write_if_changed(&path, b"abc").unwrap();
        let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        write_if_changed(&path, b"abc").unwrap();
        let again = std::fs::metadata(&path).unwrap().modified().unwrap();
        assert_eq!(modified, again);
        write_if_changed(&path, b"abcd").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"abcd");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn unique() -> u64 {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos() as u64
    }
}
