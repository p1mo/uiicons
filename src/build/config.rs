use std::collections::BTreeMap;
use std::path::Path;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::error::BuildError;
use super::paths::{read_to_string, write_if_changed};

fn default_schema() -> String {
    ".uiicons/uiicons.schema.json".to_string()
}

/// Project file `uiicons.json`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProjectConfig {
    /// Path to the generated JSON schema, usually `.uiicons/uiicons.schema.json`.
    #[serde(rename = "$schema", default = "default_schema")]
    pub schema: String,
    /// Icons to embed, keyed by the canonical name your application will use.
    pub icons: BTreeMap<String, IconConfig>,
    /// Extra explicit aliases. The value is a canonical icon key.
    #[serde(default)]
    pub aliases: BTreeMap<String, String>,
    /// Write SVG files into the project so a static server can serve them.
    #[serde(default)]
    pub export: Option<ExportConfig>,
    /// Defaults for the optional `<ui-icon>` web component.
    ///
    /// This block does not select icons and does not write files. It only
    /// configures the generated element. Static files, including `ui-icon.js`,
    /// are written only when `export.directory` is set or
    /// [`crate::build!`] is called with `export = "..."`.
    #[serde(default)]
    pub component: Option<ComponentConfig>,
}

/// One selected icon.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct IconConfig {
    /// Provider id. Dashes, underscores, and case are ignored (`simple-icons`
    /// and `simpleicons` are the same source).
    pub source: String,
    /// Upstream icon name.
    ///
    /// Most providers use a single stem (`house`). Google Material and Remix
    /// Icon use `category/name` (`action/home`, `Buildings/home-line`).
    pub icon: String,
    /// Style or size. Omitted means the provider's `default` kind.
    #[serde(default)]
    pub kind: Option<String>,
    /// Extra explicit names for this same SVG.
    #[serde(default)]
    pub aliases: Vec<String>,
}

/// Static export of the embedded SVGs.
///
/// Omitted, or present without a non-empty `directory`, means no files are
/// written. There is no implicit `public/` directory.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExportConfig {
    /// Directory relative to the package root, for example `public/uiicons`.
    ///
    /// Required to create that directory. The build does not invent one.
    pub directory: String,
    /// Also write `ui-icon.js` into that directory.
    #[serde(default)]
    pub component: bool,
}

/// Defaults copied into the generated web component.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ComponentConfig {
    /// Custom element name. Must contain a hyphen. Defaults to `ui-icon`.
    #[serde(default)]
    pub name: Option<String>,
    /// Default `name` attribute. Defaults to `home`.
    #[serde(default)]
    pub icon: Option<String>,
    /// CSS size. Defaults to `24px`.
    #[serde(default)]
    pub size: Option<String>,
    /// `stroke`, `fill`, or `none`.
    #[serde(default)]
    pub color: Option<String>,
    /// Historical name for [`Self::color`]. The original example used
    /// `"kind": "stroke"`.
    #[serde(default)]
    pub kind: Option<String>,
}

pub(crate) fn load_config(path: &Path) -> Result<ProjectConfig, BuildError> {
    let text = read_to_string(path)?;
    serde_json::from_str(&text).map_err(|source| BuildError::Config {
        path: path.to_path_buf(),
        source,
    })
}

pub(crate) fn write_schema(path: &Path) -> Result<(), BuildError> {
    let schema = schemars::schema_for!(ProjectConfig);
    let json =
        serde_json::to_string_pretty(&schema).map_err(|err| BuildError::Schema(err.to_string()))?;
    write_if_changed(path, json.as_bytes())
}

/// In-memory config used when `uiicons.json` is absent.
///
/// The file is not written. [`crate::build`] embeds an empty pack instead.
pub(crate) fn empty_config() -> ProjectConfig {
    ProjectConfig {
        schema: default_schema(),
        icons: BTreeMap::new(),
        aliases: BTreeMap::new(),
        export: None,
        component: None,
    }
}

/// Create `uiicons.json` with an empty icon map and a `$schema` link.
///
/// [`crate::update`] uses this so a first update has a file to fill in.
/// [`crate::build`] does not.
pub(crate) fn write_empty_config(path: &Path, schema: &str) -> Result<(), BuildError> {
    let value = serde_json::json!({
        "$schema": schema,
        "icons": {}
    });
    let json =
        serde_json::to_string_pretty(&value).map_err(|err| BuildError::Schema(err.to_string()))?;
    write_if_changed(path, format!("{json}\n").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readme_shape_parses() {
        let readme = r#"
        {
          "$schema": ".uiicons/uiicons.schema.json",
          "component": {
            "name": "ui-icon",
            "icon": "home",
            "size": "24px",
            "kind": "stroke"
          },
          "icons": {
            "shield": {
              "source": "phosphor",
              "icon": "shield",
              "kind": "light"
            },
            "action_123": {
              "source": "google",
              "icon": "action/123",
              "kind": "sharp"
            }
          }
        }
        "#;
        let config: ProjectConfig = serde_json::from_str(readme).unwrap();
        assert_eq!(config.icons["action_123"].icon, "action/123");
        assert_eq!(config.component.unwrap().kind.as_deref(), Some("stroke"));
    }

    #[test]
    fn source_aliases_are_plain_strings() {
        let raw = r#"{"icons":{"rust":{"source":"Simple-Icons","icon":"rust"}}}"#;
        let config: ProjectConfig = serde_json::from_str(raw).unwrap();
        assert_eq!(config.icons["rust"].kind, None);
        assert!(config.icons["rust"].aliases.is_empty());
    }
}
