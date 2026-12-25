//! Backend-maintained industry category templates for the Plugins taxonomy.
//!
//! The catalog is versioned initialization data: each release can add or
//! refine templates without a frontend release, and applying a template is
//! idempotent (existing codes are reused, missing tree nodes are created).
//! `category_templates.json` is the single source of truth for the catalog
//! content; update `catalogVersion`/`updatedAt` when the data changes.

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

use crate::PluginCategoryRecord;

const CATEGORY_TEMPLATES_JSON: &str = include_str!("category_templates.json");

/// One selectable industry in the category template library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryTemplateIndustryRecord {
    pub industry_code: String,
    pub name: String,
    pub name_en: String,
    pub sort_order: i32,
}

/// One ordered node of a template tree. Nodes are listed parent-first; a
/// `null` `parentCode` marks a root category.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryTemplateNodeRecord {
    pub code: String,
    #[serde(default)]
    pub parent_code: Option<String>,
    pub name: String,
    pub name_en: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub description_en: Option<String>,
    pub sort_order: i32,
    #[serde(default)]
    pub icon_ref: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

/// One industry-specific category template with its complete preview tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryTemplateRecord {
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
    pub node_count: u32,
    pub max_depth: u32,
    pub nodes: Vec<CategoryTemplateNodeRecord>,
}

/// Versioned catalog returned by `skillCategories.templates.list`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CategoryTemplateCatalog {
    pub catalog_version: String,
    pub updated_at: String,
    pub industries: Vec<CategoryTemplateIndustryRecord>,
    pub templates: Vec<CategoryTemplateRecord>,
}

/// Command applied by `skillCategories.templates.apply`.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyCategoryTemplateCommand {
    /// Requested category display language: `zh-CN` (default) or `en-US`.
    #[serde(default)]
    pub locale: Option<String>,
}

/// Result of applying one industry template to the caller's login scope.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryTemplateApplyResult {
    pub template_code: String,
    pub template_version: String,
    pub industry_code: String,
    pub created_count: u32,
    pub reused_count: u32,
    pub total_count: u32,
    pub items: Vec<PluginCategoryRecord>,
}

/// Parses and returns the backend-maintained template catalog.
pub fn category_template_catalog() -> CategoryTemplateCatalog {
    static CATALOG: OnceLock<CategoryTemplateCatalog> = OnceLock::new();
    CATALOG
        .get_or_init(|| {
            // The embedded JSON is validated by the contract tests at build time;
            // a malformed authored asset degrades to an empty catalog instead of
            // crashing a request.
            serde_json::from_str(CATEGORY_TEMPLATES_JSON).unwrap_or_default()
        })
        .clone()
}

/// Looks up one template by its stable code.
pub fn find_category_template(template_code: &str) -> Option<CategoryTemplateRecord> {
    category_template_catalog()
        .templates
        .into_iter()
        .find(|template| template.template_code == template_code)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn catalog_is_consistent_and_covers_every_industry() {
        let catalog = category_template_catalog();
        assert!(!catalog.catalog_version.trim().is_empty());
        assert!(!catalog.updated_at.trim().is_empty());
        assert!(catalog.industries.len() >= 15);
        let industry_codes: HashSet<&str> = catalog
            .industries
            .iter()
            .map(|industry| industry.industry_code.as_str())
            .collect();
        for industry in &catalog.industries {
            assert!(!industry.name.trim().is_empty());
            assert!(!industry.name_en.trim().is_empty());
            assert!(
                catalog
                    .templates
                    .iter()
                    .any(|template| template.industry_code == industry.industry_code),
                "industry {} has no template",
                industry.industry_code
            );
        }
        let mut template_codes = HashSet::new();
        for template in &catalog.templates {
            assert!(
                template_codes.insert(template.template_code.as_str()),
                "duplicate template {}",
                template.template_code
            );
            assert!(
                industry_codes.contains(template.industry_code.as_str()),
                "unknown industry {}",
                template.industry_code
            );
            assert!(!template.name.trim().is_empty());
            assert!(!template.name_en.trim().is_empty());
            assert!(!template.description.trim().is_empty());
            assert!(!template.description_en.trim().is_empty());
            assert_eq!(template.node_count, template.nodes.len() as u32);
            let codes: HashSet<&str> = template
                .nodes
                .iter()
                .map(|node| node.code.as_str())
                .collect();
            assert_eq!(codes.len(), template.nodes.len(), "duplicate node code");
            let mut seen: HashSet<&str> = HashSet::new();
            let mut max_depth = 0_u32;
            for (index, node) in template.nodes.iter().enumerate() {
                assert!(!node.name.trim().is_empty());
                assert!(!node.name_en.trim().is_empty());
                match node.parent_code.as_deref() {
                    None => {
                        max_depth = max_depth.max(1);
                    }
                    Some(parent) => {
                        let parent_index = template
                            .nodes
                            .iter()
                            .position(|candidate| candidate.code == parent)
                            .expect("parent is present in the same template");
                        assert!(
                            parent_index < index,
                            "parent {parent} must appear before {}",
                            node.code
                        );
                        assert!(
                            template.nodes[parent_index].parent_code.is_none(),
                            "template trees are at most two levels deep"
                        );
                        max_depth = max_depth.max(2);
                    }
                }
                seen.insert(node.code.as_str());
            }
            assert_eq!(template.max_depth, max_depth);
            assert!(template.max_depth <= 2);
        }
    }

    #[test]
    fn find_returns_template_or_none() {
        assert!(find_category_template("plugins-general").is_some());
        assert!(find_category_template("missing-template").is_none());
    }
}
