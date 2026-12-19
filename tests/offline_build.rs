//! `build()` must succeed from a local cache and must not be able to reach the network.
//! These tests do not open sockets. They call the filesystem API only.

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use uiicons::{build_with, BuildOptions};

const HOME: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" id="home"></svg>"#;
const GEAR: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" id="gear"></svg>"#;

struct Project {
    root: std::path::PathBuf,
}

impl Project {
    fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("uiicons-offline-{nanos}"));
        fs::create_dir_all(&root).unwrap();
        Self { root }
    }

    fn options(&self) -> BuildOptions {
        BuildOptions {
            manifest_dir: self.root.clone(),
            out_dir: self.root.join("out"),
            config_path: self.root.join("uiicons.json"),
            cache_dir: self.root.join("cache"),
            fetch_missing: false,
            export_directory: None,
        }
    }

    fn write_icon(&self, provider: &str, relative: &str, svg: &str) {
        let path = self.root.join("cache").join(provider).join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, svg).unwrap();
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn build_is_offline_and_aliases_share_bytes() {
    let project = Project::new();
    project.write_icon("lucide", "icons/house.svg", HOME);
    project.write_icon("tabler", "icons/outline/settings.svg", GEAR);
    fs::write(
        project.root.join("uiicons.json"),
        r#"{
          "aliases": { "start": "home" },
          "icons": {
            "home": {
              "source": "lucide",
              "icon": "home",
              "aliases": ["house-home"]
            },
            "settings": {
              "source": "Tabler",
              "icon": "settings",
              "kind": "outline"
            }
          }
        }"#,
    )
    .unwrap();

    build_with(project.options()).unwrap();
    let bytes = fs::read(
        project
            .root
            .join("out")
            .join("uiicons")
            .join("generated")
            .join("uiicons.bin"),
    )
    .unwrap();
    let icons = uiicons::EmbeddedIcons::try_load(&bytes).unwrap();
    assert_eq!(icons.len(), 2);
    assert_eq!(icons.icon_count(), 2);
    assert!(std::ptr::eq(
        icons.get("home").unwrap(),
        icons.get("house").unwrap()
    ));
    assert!(std::ptr::eq(
        icons.get("home").unwrap(),
        icons.get("house-home").unwrap()
    ));
    assert!(std::ptr::eq(
        icons.get("start").unwrap(),
        icons.get("lucide:house").unwrap()
    ));
    assert_eq!(icons.get("settings").unwrap(), GEAR.as_bytes());
    assert!(icons.get("tabler:outline:settings").is_some());
    assert!(fs::read_to_string(project.root.join("uiicons.schema.json"))
        .unwrap()
        .contains("icons"));

    let bin = project
        .root
        .join("out")
        .join("uiicons")
        .join("generated")
        .join("uiicons.bin");
    let first = fs::read(&bin).unwrap();
    build_with(project.options()).unwrap();
    assert_eq!(first, fs::read(&bin).unwrap());
}

#[test]
fn missing_cache_still_builds_the_icons_it_has() {
    let project = Project::new();
    project.write_icon("lucide", "icons/house.svg", HOME);
    fs::write(
        project.root.join("uiicons.json"),
        r#"{"icons":{"home":{"source":"lucide","icon":"house"},"gear":{"source":"tabler","icon":"settings"}}}"#,
    )
    .unwrap();
    build_with(project.options()).unwrap();
    let icons =
        uiicons::EmbeddedIcons::try_load(&fs::read(bin_path(&project.root)).unwrap()).unwrap();
    assert_eq!(icons.get("home").unwrap(), HOME.as_bytes());
    assert!(icons.get("gear").is_none());
    assert_eq!(icons.len(), 1);
}

#[test]
fn missing_config_embeds_nothing_and_writes_no_sample() {
    let project = Project::new();
    project.write_icon("lucide", "icons/house.svg", HOME);
    build_with(project.options()).unwrap();
    assert!(!project.root.join("uiicons.json").exists());
    assert!(project.root.join("cache/lucide/icons/house.svg").is_file());
    let icons =
        uiicons::EmbeddedIcons::try_load(&fs::read(bin_path(&project.root)).unwrap()).unwrap();
    assert!(icons.is_empty());
}

#[test]
fn cache_keeps_only_the_icons_listed_in_the_config() {
    let project = Project::new();
    project.write_icon("lucide", "icons/house.svg", HOME);
    project.write_icon("tabler", "icons/outline/settings.svg", GEAR);
    fs::write(
        project.root.join("uiicons.json"),
        r#"{"icons":{"home":{"source":"lucide","icon":"house"}}}"#,
    )
    .unwrap();
    build_with(project.options()).unwrap();
    assert!(project.root.join("cache/lucide/icons/house.svg").is_file());
    assert!(!project
        .root
        .join("cache/tabler/icons/outline/settings.svg")
        .exists());
    let icons =
        uiicons::EmbeddedIcons::try_load(&fs::read(bin_path(&project.root)).unwrap()).unwrap();
    assert_eq!(icons.get("home").unwrap(), HOME.as_bytes());
    assert!(icons.get("settings").is_none());

    fs::write(project.root.join("uiicons.json"), r#"{"icons":{}}"#).unwrap();
    build_with(project.options()).unwrap();
    assert!(!project.root.join("cache/lucide/icons/house.svg").exists());
    let icons =
        uiicons::EmbeddedIcons::try_load(&fs::read(bin_path(&project.root)).unwrap()).unwrap();
    assert!(icons.is_empty());
}

#[test]
fn invalid_cached_svg_is_rejected() {
    let project = Project::new();
    project.write_icon("feather", "icons/home.svg", "<html>nope</html>");
    fs::write(
        project.root.join("uiicons.json"),
        r#"{"icons":{"home":{"source":"feather","icon":"home"}}}"#,
    )
    .unwrap();
    let err = build_with(project.options()).unwrap_err();
    assert!(err.to_string().contains("not a usable SVG"), "{err}");
}

#[test]
fn explicit_alias_collision_fails() {
    let project = Project::new();
    project.write_icon("lucide", "icons/house.svg", HOME);
    project.write_icon("tabler", "icons/outline/home.svg", GEAR);
    fs::write(
        project.root.join("uiicons.json"),
        r#"{
          "icons": {
            "home": { "source": "lucide", "icon": "house" },
            "other": { "source": "tabler", "icon": "home", "aliases": ["home"] }
          }
        }"#,
    )
    .unwrap();
    let err = build_with(project.options()).unwrap_err();
    assert!(err.to_string().contains("alias `home`"), "{err}");
}

#[test]
fn automatic_name_collision_is_ambiguous() {
    let project = Project::new();
    project.write_icon("heroicons", "src/24/outline/home.svg", HOME);
    project.write_icon("tabler", "icons/outline/home.svg", GEAR);
    fs::write(
        project.root.join("uiicons.json"),
        r#"{
          "icons": {
            "from_hero": { "source": "heroicons", "icon": "home" },
            "from_tabler": { "source": "tabler", "icon": "home" }
          }
        }"#,
    )
    .unwrap();
    build_with(project.options()).unwrap();
    let icons =
        uiicons::EmbeddedIcons::try_load(&fs::read(bin_path(&project.root)).unwrap()).unwrap();
    assert!(icons.get("home").is_none());
    assert!(matches!(
        icons.try_get("home"),
        Err(uiicons::LookupError::Ambiguous { .. })
    ));
    assert!(icons.get("heroicons:home").is_some());
    assert!(icons.get("tabler:home").is_some());
    assert!(!std::ptr::eq(
        icons.get("from_hero").unwrap(),
        icons.get("from_tabler").unwrap()
    ));
}

#[test]
fn empty_selection_builds_an_empty_pack() {
    let project = Project::new();
    fs::write(project.root.join("uiicons.json"), r#"{"icons":{}}"#).unwrap();
    build_with(project.options()).unwrap();
    let icons =
        uiicons::EmbeddedIcons::try_load(&fs::read(bin_path(&project.root)).unwrap()).unwrap();
    assert!(icons.is_empty());
    assert!(icons.get("").is_none());
    assert!(matches!(
        icons.try_get("   "),
        Err(uiicons::LookupError::EmptyName)
    ));
}

#[test]
fn unknown_provider_and_bad_google_name() {
    let project = Project::new();
    fs::write(
        project.root.join("uiicons.json"),
        r#"{"icons":{"x":{"source":"nope","icon":"x"}}}"#,
    )
    .unwrap();
    let err = build_with(project.options()).unwrap_err();
    assert!(err.to_string().contains("unknown icon source"), "{err}");

    fs::write(
        project.root.join("uiicons.json"),
        r#"{"icons":{"x":{"source":"google","icon":"home","kind":"sharp"}}}"#,
    )
    .unwrap();
    let err = build_with(project.options()).unwrap_err();
    assert!(err.to_string().contains("category/name"), "{err}");
}

#[test]
fn export_writes_aliases_once_per_name_and_component() {
    let project = Project::new();
    project.write_icon("radix", "packages/radix-icons/icons/home.svg", HOME);
    fs::write(
        project.root.join("uiicons.json"),
        r#"{
          "export": { "directory": "public/uiicons", "component": true },
          "component": { "name": "ui-icon", "icon": "home", "size": "24px", "kind": "stroke" },
          "icons": {
            "home": { "source": "radix", "icon": "home", "aliases": ["house-home"] }
          }
        }"#,
    )
    .unwrap();
    build_with(project.options()).unwrap();
    let dir = project.root.join("public").join("uiicons");
    let home = fs::read(dir.join("home.svg")).unwrap();
    let alias = fs::read(dir.join("house-home.svg")).unwrap();
    assert_eq!(home, alias);
    assert!(!dir.join("radix:home.svg").exists());
    let js = fs::read_to_string(dir.join("ui-icon.js")).unwrap();
    assert!(js.contains("customElements.define(\"ui-icon\""));
    assert!(!js.contains("__ELEMENT__"));
}

#[test]
fn component_alone_does_not_create_public() {
    let project = Project::new();
    project.write_icon("radix", "packages/radix-icons/icons/home.svg", HOME);
    fs::write(
        project.root.join("uiicons.json"),
        r#"{
          "component": { "name": "ui-icon", "icon": "home", "size": "24px", "kind": "stroke" },
          "icons": {
            "home": { "source": "radix", "icon": "home" }
          }
        }"#,
    )
    .unwrap();
    build_with(project.options()).unwrap();
    assert!(
        !project.root.join("public").exists(),
        "component config must not create public/"
    );
}

#[test]
fn export_directory_option_writes_public_when_asked() {
    let project = Project::new();
    project.write_icon("radix", "packages/radix-icons/icons/home.svg", HOME);
    fs::write(
        project.root.join("uiicons.json"),
        r#"{
          "component": { "name": "ui-icon", "icon": "home", "kind": "stroke" },
          "icons": {
            "home": { "source": "radix", "icon": "home", "aliases": ["house-home"] }
          }
        }"#,
    )
    .unwrap();
    let mut options = project.options();
    options.export_directory = Some("public/uiicons".into());
    build_with(options).unwrap();
    let dir = project.root.join("public").join("uiicons");
    assert_eq!(fs::read(dir.join("home.svg")).unwrap(), HOME.as_bytes());
    assert!(dir.join("house-home.svg").is_file());
    assert!(fs::read_to_string(dir.join("ui-icon.js"))
        .unwrap()
        .contains("customElements.define(\"ui-icon\""));
}

#[test]
fn build_macro_export_writes_public_only_when_passed() {
    let project = Project::new();
    project.write_icon("radix", "packages/radix-icons/icons/home.svg", HOME);
    fs::write(
        project.root.join("uiicons.json"),
        r#"{"icons":{"home":{"source":"radix","icon":"home"}}}"#,
    )
    .unwrap();
    let _manifest = EnvVar::set("CARGO_MANIFEST_DIR", project.root.as_os_str());
    let _out = EnvVar::set("OUT_DIR", project.root.join("out").as_os_str());
    let _cache = EnvVar::set("UIICONS_CACHE_DIR", project.root.join("cache").as_os_str());

    uiicons::build!().unwrap();
    assert!(!project.root.join("public").exists());

    uiicons::build!(export = "public/uiicons").unwrap();
    assert_eq!(
        fs::read(project.root.join("public/uiicons/home.svg")).unwrap(),
        HOME.as_bytes()
    );
}

struct EnvVar {
    key: &'static str,
    prev: Option<std::ffi::OsString>,
}

impl EnvVar {
    fn set(key: &'static str, value: &std::ffi::OsStr) -> Self {
        let prev = std::env::var_os(key);
        std::env::set_var(key, value);
        Self { key, prev }
    }
}

impl Drop for EnvVar {
    fn drop(&mut self) {
        match self.prev.take() {
            Some(value) => std::env::set_var(self.key, value),
            None => std::env::remove_var(self.key),
        }
    }
}

#[test]
fn discovered_alias_file_is_applied_offline() {
    let project = Project::new();
    project.write_icon("lucide", "icons/house.svg", HOME);
    let meta = project.root.join("cache").join("_meta").join("aliases");
    fs::create_dir_all(&meta).unwrap();
    fs::write(meta.join("lucide.json"), r#"{"homepage":"house"}"#).unwrap();
    fs::write(
        project.root.join("uiicons.json"),
        r#"{"icons":{"home":{"source":"lucide","icon":"house"}}}"#,
    )
    .unwrap();
    build_with(project.options()).unwrap();
    let icons =
        uiicons::EmbeddedIcons::try_load(&fs::read(bin_path(&project.root)).unwrap()).unwrap();
    assert!(std::ptr::eq(
        icons.get("home").unwrap(),
        icons.get("homepage").unwrap()
    ));
}

fn bin_path(root: &Path) -> std::path::PathBuf {
    root.join("out")
        .join("uiicons")
        .join("generated")
        .join("uiicons.bin")
}
