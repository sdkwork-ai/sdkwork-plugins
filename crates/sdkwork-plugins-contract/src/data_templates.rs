//! Backend-maintained industry data templates for Plugins initialization.
//!
//! Data templates reference the category taxonomy nodes and are only applicable
//! after the matching industry category template has been initialized. Every
//! item code is stable so applying the same template again reuses existing
//! plugins instead of duplicating them.

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

use crate::category_templates::CategoryTemplateIndustryRecord;

const DATA_TEMPLATES_JSON: &str = include_str!("data_templates.json");

/// One concrete seed plugin belonging to a configured category.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataTemplateItemRecord {
    pub item_code: String,
    pub category_code: String,
    pub name: String,
    pub name_en: String,
    pub description: String,
    pub description_en: String,
    #[serde(default)]
    pub tags: Vec<String>,
    pub sort_order: i32,
}

/// One industry-specific data template with its items and category prerequisites.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataTemplateRecord {
    pub template_code: String,
    pub industry_code: String,
    pub industry_name: String,
    pub industry_name_en: String,
    pub name: String,
    pub name_en: String,
    pub description: String,
    pub description_en: String,
    pub version: String,
    pub sort_order: i32,
    #[serde(default)]
    pub quick_start: bool,
    #[serde(default)]
    pub required_category_codes: Vec<String>,
    pub item_count: u32,
    pub items: Vec<DataTemplateItemRecord>,
}

/// Versioned data-template catalog returned by `pluginsAdmin.dataTemplates.retrieve`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DataTemplateCatalog {
    pub catalog_version: String,
    pub updated_at: String,
    pub industries: Vec<CategoryTemplateIndustryRecord>,
    pub templates: Vec<DataTemplateRecord>,
}

/// Command applied by `pluginsAdmin.dataTemplates.apply`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyDataTemplateCommand {
    /// Requested display language: `zh-CN` (default) or `en-US`.
    #[serde(default)]
    pub locale: Option<String>,
}

/// Result of applying one industry data template.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DataTemplateApplyResult {
    pub template_code: String,
    pub template_version: String,
    pub industry_code: String,
    pub created_count: u32,
    pub reused_count: u32,
    pub total_count: u32,
}

/// Parses and returns the backend-maintained data template catalog.
pub fn data_template_catalog() -> DataTemplateCatalog {
    static CATALOG: OnceLock<DataTemplateCatalog> = OnceLock::new();
    CATALOG
        .get_or_init(|| serde_json::from_str(DATA_TEMPLATES_JSON).unwrap_or_default())
        .clone()
}

/// Looks up one data template by its stable code.
pub fn find_data_template(template_code: &str) -> Option<DataTemplateRecord> {
    data_template_catalog()
        .templates
        .into_iter()
        .find(|template| template.template_code == template_code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::category_templates::category_template_catalog;
    use std::collections::HashSet;

    #[test]
    fn catalog_is_consistent_and_items_cover_required_categories() {
        let catalog = data_template_catalog();
        let categories = category_template_catalog();
        assert!(!catalog.catalog_version.trim().is_empty());
        assert!(!catalog.updated_at.trim().is_empty());
        assert_eq!(catalog.industries.len(), categories.industries.len());
        assert_eq!(catalog.templates.len(), categories.templates.len());
        let mut template_codes = HashSet::new();
        for template in &catalog.templates {
            assert!(template_codes.insert(template.template_code.as_str()));
            assert!(!template.name.trim().is_empty());
            assert!(!template.name_en.trim().is_empty());
            assert!(!template.description.trim().is_empty());
            assert!(!template.description_en.trim().is_empty());
            assert!(!template.items.is_empty());
            assert_eq!(template.item_count, template.items.len() as u32);
            let category_template = categories
                .templates
                .iter()
                .find(|candidate| candidate.template_code == template.template_code)
                .expect("data template matches a category template");
            assert_eq!(template.industry_code, category_template.industry_code);
            assert_eq!(template.required_category_codes.len(), category_template.nodes.len());
            let mut item_codes = HashSet::new();
            let mut item_categories = HashSet::new();
            for item in &template.items {
                assert!(item_codes.insert(item.item_code.as_str()), "duplicate item code");
                assert!(item_categories.insert(item.category_code.as_str()));
                assert!(template.required_category_codes.contains(&item.category_code));
                assert!(!item.name.trim().is_empty());
                assert!(!item.name_en.trim().is_empty());
                assert!(!item.description.trim().is_empty());
                assert!(!item.description_en.trim().is_empty());
            }
            assert_eq!(item_categories.len(), template.required_category_codes.len());
        }
    }

    #[test]
    fn find_returns_template_or_none() {
        assert!(find_data_template("plugins-general").is_some());
        assert!(find_data_template("missing-template").is_none());
    }
}
