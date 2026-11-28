use std::collections::BTreeMap;

use serde::Deserialize;

use sdkwork_plugins_contract::{
    PluginArtifactSource, PluginImplementationType, PluginInstallStatus, PluginLifecycleStatus,
    PluginMarketplaceMetadata, PluginVisibility,
};

fn empty_json_object() -> serde_json::Value {
    serde_json::json!({})
}

/// Accepts both the int64-string wire form (`"123"`) and the legacy numeric
/// form (`123`) for category references.
fn deserialize_optional_i64_string<'de, D>(deserializer: D) -> Result<Option<i64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    match value {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::String(text)) => text
            .trim()
            .parse::<i64>()
            .map(Some)
            .map_err(serde::de::Error::custom),
        Some(serde_json::Value::Number(number)) => number
            .as_i64()
            .map(Some)
            .ok_or_else(|| serde::de::Error::custom("parentId must be an integer")),
        _ => Err(serde::de::Error::custom(
            "parentId must be a decimal string or an integer",
        )),
    }
}

/// Admin create command for a plugin category (`pluginsAdmin.createCategory`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePluginCategoryCommand {
    pub category_code: String,
    pub name: String,
    pub description: Option<String>,
    #[serde(default = "empty_json_object")]
    pub name_locales: serde_json::Value,
    #[serde(default = "empty_json_object")]
    pub description_locales: serde_json::Value,
    /// Registry position. Omitted appends the category after the last sibling.
    pub sort_order: Option<i32>,
    /// Initial lifecycle. Omitted creates an `active` category.
    pub lifecycle_status: Option<PluginLifecycleStatus>,
    /// Parent category id. Omitted (or `0`) creates a top-level category.
    #[serde(default, deserialize_with = "deserialize_optional_i64_string")]
    pub parent_id: Option<i64>,
    /// Drive image reference used as the category logo.
    pub icon_ref: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub attributes: BTreeMap<String, String>,
}

/// Admin partial update command for a plugin category
/// (`pluginsAdmin.updateCategory`). Omitted fields leave the stored value
/// unchanged; the category code is the record identity and is never rewritten.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePluginCategoryCommand {
    pub name: Option<String>,
    pub description: Option<String>,
    pub name_locales: Option<serde_json::Value>,
    pub description_locales: Option<serde_json::Value>,
    /// `Some(0)` moves the category to the top level.
    #[serde(default, deserialize_with = "deserialize_optional_i64_string")]
    pub parent_id: Option<i64>,
    pub sort_order: Option<i32>,
    /// An empty string clears the logo.
    pub icon_ref: Option<String>,
    pub tags: Option<Vec<String>>,
    pub attributes: Option<BTreeMap<String, String>>,
    pub lifecycle_status: Option<PluginLifecycleStatus>,
}

/// Which neighbour a registry move swaps the category with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginCategoryMoveDirection {
    Up,
    Down,
}

/// Admin registry-move command for a plugin category
/// (`pluginsAdmin.moveCategory`): moves one category one position up or down
/// inside the registry order. The category is identified by the path.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovePluginCategoryCommand {
    pub direction: PluginCategoryMoveDirection,
}

/// Admin create command for a managed plugin (`pluginsAdmin.createPlugin`).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePluginCommand {
    pub plugin_key: String,
    pub name: String,
    pub description: Option<String>,
    #[serde(default = "empty_json_object")]
    pub name_locales: serde_json::Value,
    #[serde(default = "empty_json_object")]
    pub description_locales: serde_json::Value,
    pub icon_url: Option<String>,
    #[serde(default)]
    pub featured: bool,
    #[serde(default)]
    pub featured_order: i32,
    #[serde(default = "empty_json_object")]
    pub featured_title_locales: serde_json::Value,
    #[serde(default = "empty_json_object")]
    pub featured_description_locales: serde_json::Value,
    pub featured_image_url: Option<String>,
    pub category_id: Option<i64>,
    pub category_code: Option<String>,
    pub version_label: Option<String>,
    pub provider: Option<String>,
    pub implementation_type: PluginImplementationType,
    pub visibility: Option<PluginVisibility>,
    /// Plugin manifest as a JSON object; defaults to an empty object.
    pub manifest: Option<serde_json::Value>,
    /// Package content source. Optional for legacy manifest-only plugins.
    pub source: Option<PluginArtifactSource>,
    /// Curated registry metadata. This never represents current-user install state.
    pub marketplace_metadata: Option<PluginMarketplaceMetadata>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub allowed_role_codes: Vec<String>,
}

/// Admin partial update command for a managed plugin
/// (`pluginsAdmin.updatePlugin`). Omitted fields leave the stored value
/// unchanged.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatePluginCommand {
    pub name: Option<String>,
    pub description: Option<String>,
    pub name_locales: Option<serde_json::Value>,
    pub description_locales: Option<serde_json::Value>,
    pub icon_url: Option<String>,
    pub featured: Option<bool>,
    pub featured_order: Option<i32>,
    pub featured_title_locales: Option<serde_json::Value>,
    pub featured_description_locales: Option<serde_json::Value>,
    pub featured_image_url: Option<String>,
    pub category_id: Option<i64>,
    pub category_code: Option<String>,
    pub version_label: Option<String>,
    pub provider: Option<String>,
    pub implementation_type: Option<PluginImplementationType>,
    pub visibility: Option<PluginVisibility>,
    pub manifest: Option<serde_json::Value>,
    pub source: Option<PluginArtifactSource>,
    pub marketplace_metadata: Option<PluginMarketplaceMetadata>,
    pub install_status: Option<PluginInstallStatus>,
    pub tags: Option<Vec<String>>,
    pub allowed_role_codes: Option<Vec<String>>,
    pub lifecycle_status: Option<PluginLifecycleStatus>,
}

/// One member of a shelf being placed.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FeaturedShelfMemberCommand {
    /// The owning catalog's key for the record, such as a plugin key.
    pub item_key: String,
    #[serde(default)]
    pub sort_order: i32,
    /// Whether "install the whole collection" includes this member.
    #[serde(default = "default_true")]
    pub install_with_collection: bool,
    pub display_name: Option<String>,
    pub display_description: Option<String>,
}

fn default_true() -> bool {
    true
}

/// Place or replace one curated shelf.
///
/// The whole shelf arrives at once: its copy, its presentation kind and the
/// members in order. Replacing the set is what makes curation editing
/// idempotent, and it keeps a member's removal a single request.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertFeaturedShelfCommand {
    /// `plugin`, `skill`, `mcp` or `expert`.
    pub scope: String,
    /// Stable handle inside the scope.
    pub shelf_code: String,
    /// `item` (one card) or `collection` (a card that opens its members).
    pub kind: String,
    pub title: String,
    pub description: Option<String>,
    #[serde(default = "empty_json_object")]
    pub title_locales: serde_json::Value,
    #[serde(default = "empty_json_object")]
    pub description_locales: serde_json::Value,
    pub artwork_url: Option<String>,
    #[serde(default)]
    pub sort_order: i32,
    /// `private`, `organization`, `tenant` or `public`.
    pub visibility: Option<String>,
    #[serde(default)]
    pub allowed_role_codes: Vec<String>,
    pub members: Vec<FeaturedShelfMemberCommand>,
}
