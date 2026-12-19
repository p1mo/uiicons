use std::path::{Component, Path, PathBuf};

use super::config::{ComponentConfig, ProjectConfig};
use super::error::BuildError;
use super::paths::write_if_changed;
use crate::EmbeddedIcons;

const COMPONENT_JS: &str = include_str!("ui-icon.js");

pub(crate) fn export_project(
    manifest_dir: &Path,
    config: &ProjectConfig,
    icons: &EmbeddedIcons,
    export_directory: Option<&str>,
) -> Result<(), BuildError> {
    let Some(directory) = resolve_export_directory(manifest_dir, config, export_directory)? else {
        return Ok(());
    };
    for (name, svg) in icons.iter() {
        if !safe_export_name(name) {
            continue;
        }
        write_if_changed(&directory.join(format!("{name}.svg")), svg)?;
    }
    if write_component(config) {
        let component = config.component.clone().unwrap_or(ComponentConfig {
            name: None,
            icon: None,
            size: None,
            color: None,
            kind: None,
        });
        let js = render_component(&component)?;
        write_if_changed(&directory.join("ui-icon.js"), js.as_bytes())?;
    }
    Ok(())
}

/// Directory to write, if the caller opted in.
///
/// `export_directory` (from [`crate::build!`] or [`crate::BuildOptions`]) wins.
/// Otherwise `export.directory` in `uiicons.json` is used. A `component` block
/// never implies `public/uiicons`.
fn resolve_export_directory(
    manifest_dir: &Path,
    config: &ProjectConfig,
    export_directory: Option<&str>,
) -> Result<Option<PathBuf>, BuildError> {
    let relative = if let Some(directory) = nonempty(export_directory) {
        directory
    } else if let Some(directory) = config
        .export
        .as_ref()
        .and_then(|export| nonempty(Some(export.directory.as_str())))
    {
        directory
    } else {
        return Ok(None);
    };
    Ok(Some(project_relative(manifest_dir, relative)?))
}

fn nonempty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

fn write_component(config: &ProjectConfig) -> bool {
    config.component.is_some()
        || config
            .export
            .as_ref()
            .is_some_and(|export| export.component)
}

fn project_relative(manifest_dir: &Path, directory: &str) -> Result<PathBuf, BuildError> {
    let path = Path::new(directory);
    let escapes = path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_) | Component::CurDir));
    if directory.trim().is_empty() || escapes {
        return Err(BuildError::ExportPath {
            directory: directory.to_string(),
        });
    }
    Ok(manifest_dir.join(path))
}

fn safe_export_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_lowercase() || first.is_ascii_digit())
        && chars.all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_' || c == '.'
        })
}

fn render_component(component: &ComponentConfig) -> Result<String, BuildError> {
    let element = element_name(component.name.as_deref().unwrap_or("ui-icon"))?;
    let icon = js_string(component.icon.as_deref().unwrap_or("home"));
    let size = js_string(component.size.as_deref().unwrap_or("24px"));
    let color = color_mode(
        component
            .color
            .as_deref()
            .or(component.kind.as_deref())
            .unwrap_or("stroke"),
    )?;
    Ok(COMPONENT_JS
        .replace("__ELEMENT__", &element)
        .replace("__DEFAULT_NAME__", &icon)
        .replace("__DEFAULT_SIZE__", &size)
        .replace("__DEFAULT_COLOR__", &color))
}

fn element_name(name: &str) -> Result<String, BuildError> {
    let name = name.trim().to_ascii_lowercase();
    let ok = name.contains('-')
        && name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if ok {
        Ok(name)
    } else {
        Err(BuildError::ElementName { name })
    }
}

fn color_mode(color: &str) -> Result<String, BuildError> {
    let color = color.trim().to_ascii_lowercase();
    if matches!(color.as_str(), "stroke" | "fill" | "none") {
        Ok(color)
    } else {
        Err(BuildError::ComponentColor { color })
    }
}

fn js_string(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace('"', "\\\"")
        .replace('<', "\\u003c")
        .replace(['\n', '\r'], "")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn component_template_substitutes_and_rejects_bad_names() {
        let js = render_component(&ComponentConfig {
            name: Some("ui-icon".into()),
            icon: Some("home".into()),
            size: Some("24px".into()),
            color: None,
            kind: Some("stroke".into()),
        })
        .unwrap();
        assert!(js.contains("customElements.define(\"ui-icon\""));
        assert!(js.contains("\"home\""));
        assert!(!js.contains("__ELEMENT__"));
        assert!(element_name("Icon").is_err());
        assert!(color_mode("rainbow").is_err());
    }

    #[test]
    fn export_names_skip_qualified_and_slashes() {
        assert!(safe_export_name("house-home"));
        assert!(!safe_export_name("lucide:house"));
        assert!(!safe_export_name("action/home"));
        assert!(!safe_export_name(".hidden"));
    }

    #[test]
    fn component_config_does_not_choose_public() {
        let config: ProjectConfig =
            serde_json::from_str(r#"{"component":{"name":"ui-icon"},"icons":{}}"#).unwrap();
        let root = Path::new("/work");
        assert!(resolve_export_directory(root, &config, None)
            .unwrap()
            .is_none());
        let chosen = resolve_export_directory(root, &config, Some("public/uiicons"))
            .unwrap()
            .unwrap();
        assert_eq!(chosen, root.join("public").join("uiicons"));
        assert!(resolve_export_directory(root, &config, Some("  "))
            .unwrap()
            .is_none());
    }
}
