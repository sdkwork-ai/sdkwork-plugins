use sdkwork_plugins_contract::{
    PluginCategoryRecord, PluginInstallationSyncCommand, PluginRecord,
};
use sdkwork_featured_contract::{FeaturedShelfRecord};
use sdkwork_utils_rust::{SdkWorkPageData, SdkWorkResourceData};
use sdkwork_utils_rust::data_visibility::{
    VisibilityFilter, VisibilityPolicy, VisibilityViewer,
};

use crate::list_query::SdkWorkListQuery;
use crate::response::{ApiProblem, ApiResult, item_data, page_data_from_total};

async fn catalog_visibility<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &sdkwork_intelligence_plugins_service::PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    viewer_role_codes: &[String],
) -> ApiResult<VisibilityFilter> {
    // The policy row is the single authority. Reading it per request keeps an
    // admin switch effective immediately in this process and in every other
    // instance, with no TTL window that could keep a newly restricted catalog
    // open. The read is one primary-key lookup.
    let record = service
        .get_visibility_policy(tenant_id, organization_id)
        .await?;
    let policy = VisibilityPolicy {
        role_restriction_enabled: record.role_restriction_enabled,
        version: record.version,
    };
    Ok(VisibilityFilter::new(
        &policy,
        VisibilityViewer::new(viewer_role_codes.iter().cloned()),
    ))
}

pub async fn list_plugins_with_roles<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &sdkwork_intelligence_plugins_service::PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    query: &SdkWorkListQuery,
    viewer_role_codes: &[String],
) -> ApiResult<SdkWorkPageData<PluginRecord>> {
    query.validate()?;
    // The marketplace lists what a visitor can install: only active plugins
    // inside the caller's visibility scope. The store applies the scope, view
    // filter and keyword before it cuts the page, so `totalItems` is the
    // visible catalogue size.
    let (limit, offset) = page_window(query);
    let visibility =
        catalog_visibility(service, tenant_id, organization_id, viewer_role_codes).await?;
    let (items, total) = service
        .list_catalog_plugins_page(
            tenant_id,
            organization_id,
            user_id,
            &query.catalog_filter(),
            query.featured_only,
            query.plugin_sort()?,
            query.search_keyword(),
            limit,
            offset,
            &visibility,
        )
        .await?;
    Ok(page_data_from_total(items, total, query))
}

/// The curated shelves of one catalog scope.
///
/// A shelf is a single placement or a collection, and its members are item keys
/// the catalog resolves against the records it already loaded — so this surface
/// returns curation only, never a second copy of a catalog record.
///
/// The plugin catalog is the catalog this application owns, so its App
/// surface enforces both halves of the shelf security boundary: the shelf's own
/// audience/role grants, and each plugin member's catalog visibility (role
/// policy, organization/owner audience, active lifecycle and category). A shelf
/// whose visible member set is empty disappears instead of leaking its title or
/// a hidden member key. The admin listing keeps every shelf and member for
/// editing. Other scopes are curation owned by their own catalogs; their
/// policies cannot be evaluated from this repository and stay unchanged here.
pub async fn list_featured_shelves<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &sdkwork_intelligence_plugins_service::PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    scope: &str,
    viewer_role_codes: &[String],
) -> ApiResult<SdkWorkPageData<FeaturedShelfRecord>> {
    let shelves = if scope == "plugin" {
        let visibility =
            catalog_visibility(service, tenant_id, organization_id, viewer_role_codes).await?;
        let mut visible_shelves = Vec::new();
        for record in service
            .list_featured_shelves_with_access(tenant_id, organization_id, scope)
            .await?
        {
            if !record.audience_allows(organization_id, user_id)
                || !record.role_allows(&visibility)
            {
                continue;
            }
            let mut shelf = record.shelf;
            let mut visible_items = Vec::with_capacity(shelf.items.len());
            for item in shelf.items.drain(..) {
                let visible = service
                    .get_catalog_plugin_for_viewer(
                        tenant_id,
                        organization_id,
                        user_id,
                        &item.item_key,
                        &visibility,
                    )
                    .await?
                    .is_some();
                if visible {
                    visible_items.push(item);
                }
            }
            shelf.items = visible_items;
            if !shelf.items.is_empty() {
                visible_shelves.push(shelf);
            }
        }
        visible_shelves
    } else {
        // Skills, MCP and experts own their catalogs and their role policies.
        // This repository cannot read those policies or their resource
        // visibility, so it keeps returning their curation unchanged for the
        // existing clients; each owning catalog's dedicated App route must
        // enforce its own shelf/member filtering.
        service
            .list_featured_shelves(tenant_id, organization_id, scope)
            .await?
    };
    let total = shelves.len() as i64;
    Ok(SdkWorkPageData {
        items: shelves,
        page_info: sdkwork_utils_rust::PageInfo {
            mode: sdkwork_utils_rust::PageMode::Offset,
            page: Some(1),
            page_size: Some(total.max(1).min(i64::from(i32::MAX)) as i32),
            total_items: Some(total.to_string()),
            total_pages: Some(if total == 0 { 0 } else { 1 }),
            next_cursor: None,
            has_more: Some(false),
        },
    })
}

pub async fn retrieve_plugin_with_roles<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &sdkwork_intelligence_plugins_service::PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    plugin_key: &str,
    viewer_role_codes: &[String],
) -> ApiResult<SdkWorkResourceData<PluginRecord>> {
    // The marketplace retrieves only what it would list: an unpublished or
    // out-of-scope plugin must not be readable by its key either, so the store
    // query carries the same lifecycle and visibility gate as the list.
    let visibility =
        catalog_visibility(service, tenant_id, organization_id, viewer_role_codes).await?;
    let Some(record) = service
        .get_catalog_plugin_for_viewer(tenant_id, organization_id, user_id, plugin_key, &visibility)
        .await?
    else {
        return Err(ApiProblem::not_found(format!(
            "plugin {plugin_key} is not visible in the catalog"
        )));
    };
    Ok(item_data(record))
}

pub async fn list_categories<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &sdkwork_intelligence_plugins_service::PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<PluginCategoryRecord>> {
    query.validate()?;
    // The marketplace lists the taxonomy a visitor can file against: only
    // active categories, in registry order. Archived/draft categories stay
    // visible to the backend administration surface only, and the store total
    // counts only the rows this surface can see.
    let (limit, offset) = page_window(query);
    let (items, total) = service
        .list_catalog_categories_page(
            tenant_id,
            organization_id,
            &query.catalog_filter(),
            query.search_keyword(),
            limit,
            offset,
        )
        .await?;
    Ok(page_data_from_total(items, total, query))
}

pub async fn sync_installation_with_roles<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &sdkwork_intelligence_plugins_service::PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    host_id: &str,
    command: PluginInstallationSyncCommand,
    viewer_role_codes: &[String],
) -> ApiResult<sdkwork_utils_rust::SdkWorkResourceData<sdkwork_plugins_contract::PluginInstallationRecord>> {
    let visibility =
        catalog_visibility(service, tenant_id, organization_id, viewer_role_codes).await?;
    let record = service
        .sync_installation_for_viewer(tenant_id, organization_id, user_id, host_id, command, &visibility)
        .await?;
    Ok(item_data(record))
}

/// Compatibility wrapper for callers without a viewer role scope (tests and
/// internal previews). The HTTP surface always calls the `_with_roles` form.
pub async fn list_plugins<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &sdkwork_intelligence_plugins_service::PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<PluginRecord>> {
    list_plugins_with_roles(service, tenant_id, organization_id, user_id, query, &[]).await
}

pub async fn retrieve_plugin<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &sdkwork_intelligence_plugins_service::PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    plugin_key: &str,
) -> ApiResult<SdkWorkResourceData<PluginRecord>> {
    retrieve_plugin_with_roles(service, tenant_id, organization_id, user_id, plugin_key, &[]).await
}

pub async fn sync_installation<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &sdkwork_intelligence_plugins_service::PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    host_id: &str,
    command: PluginInstallationSyncCommand,
) -> ApiResult<sdkwork_utils_rust::SdkWorkResourceData<sdkwork_plugins_contract::PluginInstallationRecord>> {
    sync_installation_with_roles(
        service,
        tenant_id,
        organization_id,
        user_id,
        host_id,
        command,
        &[],
    )
    .await
}

/// `(limit, offset)` window handed to the store paged query.
fn page_window(query: &SdkWorkListQuery) -> (i64, i64) {
    let limit = i64::from(query.effective_page_size());
    let offset = (i64::from(query.effective_page()) - 1) * limit;
    (limit, offset)
}

/// Reference predicate for the plugin catalog view. The HTTP path now pushes
/// both filters and the keyword into the repository; this helper stays as the
/// unit-test oracle for the rules the store predicates must mirror.
#[cfg(test)]
fn filter_by_keyword<T, F>(items: Vec<T>, query: &SdkWorkListQuery, matches: F) -> Vec<T>
where
    F: Fn(&T, &str) -> bool,
{
    let Some(keyword) = query.search_keyword() else {
        return items;
    };
    let keyword = keyword.to_lowercase();
    items
        .into_iter()
        .filter(|item| matches(item, keyword.as_str()))
        .collect()
}

#[cfg(test)]
fn filter_plugins(items: Vec<PluginRecord>, query: &SdkWorkListQuery) -> Vec<PluginRecord> {
    let filter = query.catalog_filter();
    let items = items
        .into_iter()
        .filter(|item| filter.allows(item.category_code.as_deref(), &item.allowed_role_codes))
        .collect();
    filter_by_keyword(items, query, |item, keyword| {
        item.name.to_lowercase().contains(keyword)
            || item.plugin_key.to_lowercase().contains(keyword)
            || item
                .description
                .as_deref()
                .unwrap_or("")
                .to_lowercase()
                .contains(keyword)
            || item
                .category_code
                .as_deref()
                .unwrap_or("")
                .to_lowercase()
                .contains(keyword)
            || item
                .tags
                .iter()
                .any(|tag| tag.to_lowercase().contains(keyword))
    })
}

#[cfg(test)]
mod tests {
    use sdkwork_intelligence_plugins_service::PluginsRepository;
    use sdkwork_featured_contract::{FeaturedShelfItemRecord, FeaturedShelfRecord};
    use sdkwork_plugins_contract::{
    PluginImplementationType, PluginInstallStatus, PluginInstallTarget, PluginLifecycleStatus,
        PluginMedia, PluginVisibility,
    };
    use sdkwork_utils_rust::CatalogViewQuery;

    use super::*;

    fn plugin(key: &str, category: Option<&str>, roles: &[&str]) -> PluginRecord {
        PluginRecord {
            id: 1,
            uuid: String::new(),
            organization_id: 0,
            owner_user_id: 0,
            plugin_key: key.to_string(),
            name: key.to_string(),
            description: None,
            name_locales: serde_json::json!({}),
            description_locales: serde_json::json!({}),
            icon_url: None,
            usage_count: 0,
            featured: false,
            featured_order: 0,
            featured_title_locales: serde_json::json!({}),
            featured_description_locales: serde_json::json!({}),
            featured_image_url: None,
            category_id: None,
            category_code: category.map(str::to_string),
            version_label: "1.0.0".to_string(),
            provider: None,
            implementation_type: PluginImplementationType::SdkworkNative,
            visibility: PluginVisibility::Tenant,
            manifest: serde_json::json!({}),
            source: None,
            marketplace_metadata: None,
            catalog_provider: "sdkwork".to_string(),
            catalog_url: None,
            catalog_page_url: None,
            owner_login: None,
            npm_package: None,
            tarball_url: None,
            repository_url: None,
            repository_path: None,
            repository_ref: None,
            registry_version: None,
            added_on: None,
            stars_count: 0,
            stars_checked_at: None,
            downloads_count: 0,
            downloads_start: None,
            downloads_end: None,
            downloads_checked_at: None,
            is_deprecated: false,
            replaced_by_catalog_url: None,
            catalog_revision: None,
            install_target: None,
            install_targets: Vec::new(),
            media: Vec::new(),
            capabilities: Vec::new(),
            capability_red_lines: Vec::new(),
            install_status: PluginInstallStatus::Available,
            tags: vec![],
            allowed_role_codes: roles.iter().map(|role| role.to_string()).collect(),
            lifecycle_status: PluginLifecycleStatus::Active,
            version: 0,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    fn keys(items: &[PluginRecord]) -> Vec<&str> {
        items.iter().map(|item| item.plugin_key.as_str()).collect()
    }

    fn query(category_code: Option<&str>, role_codes: Option<&str>) -> SdkWorkListQuery {
        SdkWorkListQuery {
            catalog: CatalogViewQuery {
                category_code: category_code.map(str::to_string),
                role_codes: role_codes.map(str::to_string),
            },
            ..Default::default()
        }
    }

    fn catalog() -> Vec<PluginRecord> {
        vec![
            plugin("search", Some("data-retrieval"), &[]),
            plugin("ocr", Some("image-processing"), &[]),
            plugin("audit", Some("document-processing"), &["org_auditor"]),
        ]
    }

    fn scoped_plugin(
        key: &str,
        visibility: PluginVisibility,
        organization_id: u64,
        owner_user_id: u64,
    ) -> PluginRecord {
        let mut record = plugin(key, Some("code-development"), &[]);
        record.visibility = visibility;
        record.organization_id = organization_id;
        record.owner_user_id = owner_user_id;
        record
    }

    async fn seed(
        repository: &sdkwork_intelligence_plugins_service::InMemoryPluginRepository,
        tenant_id: u64,
        record: PluginRecord,
    ) {
        repository
            .create_plugin(tenant_id, 1, record)
            .await
            .expect("seed plugin");
    }

    fn sorted_keys(items: &[PluginRecord]) -> Vec<String> {
        let mut keys = items
            .iter()
            .map(|item| item.plugin_key.clone())
            .collect::<Vec<_>>();
        keys.sort();
        keys
    }

    fn roles(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn all_view_keeps_every_category_and_role() {
        let filtered = filter_plugins(catalog(), &query(None, None));
        assert_eq!(keys(&filtered), vec!["search", "ocr", "audit"]);
    }

    #[test]
    fn category_filter_keeps_only_the_selected_category() {
        let filtered = filter_plugins(catalog(), &query(Some("image-processing"), None));
        assert_eq!(keys(&filtered), vec!["ocr"]);

        let all_selector = filter_plugins(catalog(), &query(Some("all"), None));
        assert_eq!(keys(&all_selector), vec!["search", "ocr", "audit"]);
    }

    #[test]
    fn role_scope_keeps_open_plugins_and_the_named_role() {
        let operator = filter_plugins(catalog(), &query(None, Some("org_auditor")));
        assert_eq!(keys(&operator), vec!["search", "ocr", "audit"]);

        let other_role = filter_plugins(catalog(), &query(None, Some("org_operations")));
        assert_eq!(keys(&other_role), vec!["search", "ocr"]);
    }

    #[test]
    fn category_and_role_filters_compose() {
        let filtered = filter_plugins(
            catalog(),
            &query(Some("document-processing"), Some("org_admin")),
        );
        assert!(filtered.is_empty());
    }

    #[tokio::test]
    async fn featured_filter_runs_before_pagination_and_counts_only_featured_rows() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsRepository, PluginsService,
        };

        let repository = InMemoryPluginRepository::default();
        for (key, featured, featured_order, usage_count) in [
            ("featured-beta", true, 1, 80),
            ("ordinary", false, 0, 0),
            ("featured-later", true, 2, 999),
            ("featured-popular", true, 1, 90),
            ("featured-alpha", true, 1, 80),
        ] {
            let mut record = plugin(key, Some("code-development"), &[]);
            record.featured = featured;
            record.featured_order = featured_order;
            record.usage_count = usage_count;
            repository
                .create_plugin(7, 1, record)
                .await
                .expect("seed plugin");
        }
        let service = PluginsService::new(repository);
        let mut query = paged_query(1, 2, None);
        query.featured_only = true;

        let first = list_plugins(&service, 7, 0, 0, &query)
            .await
            .expect("featured page");
        assert_eq!(
            keys(&first.items),
            vec!["featured-popular", "featured-alpha"]
        );
        assert_eq!(first.page_info.total_items.as_deref(), Some("4"));

        query.page = Some(2);
        let second = list_plugins(&service, 7, 0, 0, &query)
            .await
            .expect("featured page two");
        assert_eq!(keys(&second.items), vec!["featured-beta", "featured-later"]);
        assert_eq!(second.page_info.total_items.as_deref(), Some("4"));
        let mut paged_keys = keys(&first.items)
            .into_iter()
            .chain(keys(&second.items))
            .collect::<Vec<_>>();
        paged_keys.sort_unstable();
        assert_eq!(
            paged_keys,
            vec![
                "featured-alpha",
                "featured-beta",
                "featured-later",
                "featured-popular"
            ]
        );
    }

    #[tokio::test]
    async fn usage_count_sort_runs_before_pagination() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsRepository, PluginsService,
        };

        let repository = InMemoryPluginRepository::default();
        for (key, usage_count) in [("alpha", 12), ("beta", 93), ("gamma", 47)] {
            let mut record = plugin(key, Some("code-development"), &[]);
            record.usage_count = usage_count;
            repository
                .create_plugin(7, 1, record)
                .await
                .expect("seed plugin");
        }
        let service = PluginsService::new(repository);
        let mut query = paged_query(1, 2, None);
        query.sort = Some("usage_count_desc".to_string());

        let first = list_plugins(&service, 7, 0, 0, &query)
            .await
            .expect("popular plugin page");
        assert_eq!(keys(&first.items), vec!["beta", "gamma"]);
        assert_eq!(first.page_info.total_items.as_deref(), Some("3"));

        query.page = Some(2);
        let second = list_plugins(&service, 7, 0, 0, &query)
            .await
            .expect("popular plugin page two");
        assert_eq!(keys(&second.items), vec!["alpha"]);
        assert_eq!(second.page_info.total_items.as_deref(), Some("3"));
    }

    #[tokio::test]
    async fn omitted_sort_keeps_newest_first_order() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsRepository, PluginsService,
        };

        let repository = InMemoryPluginRepository::default();
        for key in ["zulu-older", "alpha-newer"] {
            repository
                .create_plugin(7, 1, plugin(key, Some("code-development"), &[]))
                .await
                .expect("seed plugin");
        }
        let service = PluginsService::new(repository);
        let query = paged_query(1, 10, None);

        let result = list_plugins(&service, 7, 0, 0, &query)
            .await
            .expect("newest-first catalog");

        assert_eq!(keys(&result.items), vec!["alpha-newer", "zulu-older"]);
    }

    #[tokio::test]
    async fn localized_plugin_copy_is_searchable() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsRepository, PluginsService,
        };

        let repository = InMemoryPluginRepository::default();
        let mut record = plugin("web-search", Some("data-retrieval"), &[]);
        record.name_locales = serde_json::json!({ "en-US": "Web Search" });
        record.description_locales = serde_json::json!({ "en-US": "Search current events" });
        repository
            .create_plugin(7, 1, record)
            .await
            .expect("seed localized plugin");
        let service = PluginsService::new(repository);
        let query = SdkWorkListQuery {
            q: Some("current events".to_string()),
            ..Default::default()
        };

        let result = list_plugins(&service, 7, 0, 0, &query)
            .await
            .expect("search localized plugin");
        assert_eq!(keys(&result.items), vec!["web-search"]);
    }

    fn category(code: &str, status: PluginLifecycleStatus) -> PluginCategoryRecord {
        PluginCategoryRecord {
            id: 1,
            uuid: String::new(),
            organization_id: 0,
            category_code: code.to_string(),
            name: code.to_string(),
            description: None,
            name_locales: serde_json::json!({}),
            description_locales: serde_json::json!({}),
            parent_id: 0,
            sort_order: 10,
            icon_ref: None,
            tags: Vec::new(),
            attributes: std::collections::BTreeMap::new(),
            lifecycle_status: status,
            version: 0,
            created_at: String::new(),
            updated_at: String::new(),
        }
    }

    #[tokio::test]
    async fn marketplace_categories_keep_only_active_registry_rows() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsRepository, PluginsService,
        };

        let repository = InMemoryPluginRepository::default();
        for row in [
            category("code-development", PluginLifecycleStatus::Active),
            category("data-retrieval", PluginLifecycleStatus::Draft),
            category("business-apps", PluginLifecycleStatus::Archived),
        ] {
            let seeded = repository
                .create_category(7, 0, 1, row)
                .await
                .expect("seed category");
            assert!(seeded.is_some(), "seeded category must be inserted");
        }
        let service = PluginsService::new(repository);

        // The administration surface still sees the whole registry...
        let admin = service
            .list_categories(7, 0)
            .await
            .expect("admin categories");
        assert_eq!(admin.len(), 3);

        // ...while the marketplace lists only what a visitor can file against.
        let page = list_categories(&service, 7, 0, &SdkWorkListQuery::default())
            .await
            .expect("catalog categories");
        let codes = page
            .items
            .iter()
            .map(|item| item.category_code.as_str())
            .collect::<Vec<_>>();
        assert_eq!(codes, vec!["code-development"]);
    }

    #[tokio::test]
    async fn marketplace_plugins_keep_only_active_records() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsRepository, PluginsService,
        };

        let repository = InMemoryPluginRepository::default();
        for (key, status) in [
            ("live-plugin", PluginLifecycleStatus::Active),
            ("draft-plugin", PluginLifecycleStatus::Draft),
            ("archived-plugin", PluginLifecycleStatus::Archived),
        ] {
            let mut record = plugin(key, Some("code-development"), &[]);
            record.lifecycle_status = status;
            repository
                .create_plugin(7, 1, record)
                .await
                .expect("seed plugin");
        }
        let service = PluginsService::new(repository);

        let admin = service.list_plugins(7, 0).await.expect("admin plugins");
        assert_eq!(admin.len(), 3);

        let page = list_plugins(&service, 7, 0, 0, &SdkWorkListQuery::default())
            .await
            .expect("catalog plugins");
        assert_eq!(keys(&page.items), vec!["live-plugin"]);
    }

    #[tokio::test]
    async fn marketplace_retrieve_hides_unpublished_plugins() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsRepository, PluginsService,
        };

        let repository = InMemoryPluginRepository::default();
        for (key, status) in [
            ("live-plugin", PluginLifecycleStatus::Active),
            ("draft-plugin", PluginLifecycleStatus::Draft),
        ] {
            let mut record = plugin(key, Some("code-development"), &[]);
            record.lifecycle_status = status;
            repository
                .create_plugin(7, 1, record)
                .await
                .expect("seed plugin");
        }
        let service = PluginsService::new(repository);

        let live = retrieve_plugin(&service, 7, 0, 0, "live-plugin")
            .await
            .expect("a published plugin is readable");
        assert_eq!(live.item.plugin_key, "live-plugin");

        // The catalog list hides drafts; retrieving one by key must 404 rather
        // than leak it.
        let hidden = retrieve_plugin(&service, 7, 0, 0, "draft-plugin")
            .await
            .expect_err("a draft plugin is not part of the catalog");
        assert!(
            format!("{hidden:?}").contains("is not visible in the catalog"),
            "expected a not-found catalog error, got {hidden:?}"
        );

        // The administration surface still reads it.
        let admin = service
            .get_plugin(7, 0, "draft-plugin")
            .await
            .expect("admin reads the draft");
        assert_eq!(admin.lifecycle_status, PluginLifecycleStatus::Draft);
    }

    fn paged_query(page: i32, page_size: i32, category: Option<&str>) -> SdkWorkListQuery {
        SdkWorkListQuery {
            page: Some(page),
            page_size: Some(page_size),
            catalog: CatalogViewQuery {
                category_code: category.map(str::to_string),
                role_codes: None,
            },
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn page_two_returns_the_filtered_tail_and_the_filtered_total() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsRepository, PluginsService,
        };

        let repository = InMemoryPluginRepository::default();
        for key in ["alpha", "beta", "gamma"] {
            repository
                .create_plugin(7, 1, plugin(key, Some("data-retrieval"), &[]))
                .await
                .expect("seed plugin");
        }
        let service = PluginsService::new(repository);

        let first = list_plugins(
            &service,
            7,
            0,
            0,
            &paged_query(1, 2, Some("data-retrieval")),
        )
        .await
        .expect("first page");
        let second = list_plugins(
            &service,
            7,
            0,
            0,
            &paged_query(2, 2, Some("data-retrieval")),
        )
        .await
        .expect("second page");

        assert_eq!(first.items.len(), 2);
        assert_eq!(second.items.len(), 1);
        assert_eq!(second.page_info.total_items.as_deref(), Some("3"));
        assert_eq!(second.page_info.total_pages, Some(2));
        assert_eq!(second.page_info.has_more, Some(false));

        let tail_key = second.items[0].plugin_key.as_str();
        let mut seen = keys(&first.items);
        assert!(!seen.contains(&tail_key));
        seen.push(tail_key);
        seen.sort_unstable();
        assert_eq!(seen, vec!["alpha", "beta", "gamma"]);
    }

    #[tokio::test]
    async fn category_filter_pages_the_filtered_total_not_the_unfiltered_one() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsRepository, PluginsService,
        };

        let repository = InMemoryPluginRepository::default();
        for key in ["search", "index", "crawl"] {
            repository
                .create_plugin(7, 1, plugin(key, Some("data-retrieval"), &[]))
                .await
                .expect("seed data-retrieval plugin");
        }
        for key in ["ocr", "segment"] {
            repository
                .create_plugin(7, 1, plugin(key, Some("image-processing"), &[]))
                .await
                .expect("seed image-processing plugin");
        }
        let service = PluginsService::new(repository);

        let page = list_plugins(
            &service,
            7,
            0,
            0,
            &paged_query(1, 2, Some("data-retrieval")),
        )
        .await
        .expect("filtered page");
        assert_eq!(page.items.len(), 2);
        assert_eq!(
            page.page_info.total_items.as_deref(),
            Some("3"),
            "totalItems must count the filtered rows, not every plugin"
        );
        assert!(
            page.items
                .iter()
                .all(|item| item.category_code.as_deref() == Some("data-retrieval"))
        );
    }

    #[tokio::test]
    async fn catalog_pages_hide_admin_only_plugins_across_pages() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsRepository, PluginsService,
        };

        let repository = InMemoryPluginRepository::default();
        for (key, status) in [
            ("live-one", PluginLifecycleStatus::Active),
            ("live-two", PluginLifecycleStatus::Active),
            ("draft", PluginLifecycleStatus::Draft),
            ("archived", PluginLifecycleStatus::Archived),
        ] {
            let mut record = plugin(key, Some("code-development"), &[]);
            record.lifecycle_status = status;
            repository
                .create_plugin(7, 1, record)
                .await
                .expect("seed plugin");
        }
        let service = PluginsService::new(repository);

        let admin = service.list_plugins(7, 0).await.expect("admin plugins");
        assert_eq!(admin.len(), 4);

        let mut visible = Vec::new();
        for page in 1..=2 {
            let result = list_plugins(&service, 7, 0, 0, &paged_query(page, 1, None))
                .await
                .expect("catalog page");
            assert_eq!(result.items.len(), 1);
            assert_eq!(result.page_info.total_items.as_deref(), Some("2"));
            assert!(
                result
                    .items
                    .iter()
                    .all(|item| item.lifecycle_status == PluginLifecycleStatus::Active)
            );
            visible.extend(keys(&result.items).into_iter().map(str::to_string));
        }
        visible.sort_unstable();
        assert_eq!(
            visible,
            vec!["live-one".to_string(), "live-two".to_string()]
        );
    }

    #[tokio::test]
    async fn catalog_hides_private_plugins_from_other_users() {
        let repository = sdkwork_intelligence_plugins_service::InMemoryPluginRepository::default();
        seed(
            &repository,
            7,
            scoped_plugin("owner-only", PluginVisibility::Private, 0, 42),
        )
        .await;
        let service = sdkwork_intelligence_plugins_service::PluginsService::new(repository);

        let owner = list_plugins(&service, 7, 0, 42, &SdkWorkListQuery::default())
            .await
            .expect("owner catalog");
        assert_eq!(keys(&owner.items), vec!["owner-only"]);
        assert_eq!(owner.page_info.total_items.as_deref(), Some("1"));

        // Same tenant, same organization, different user: hidden from the list
        // and from its own retrieve route.
        let colleague = list_plugins(&service, 7, 0, 43, &SdkWorkListQuery::default())
            .await
            .expect("colleague catalog");
        assert!(colleague.items.is_empty());
        assert_eq!(
            colleague.page_info.total_items.as_deref(),
            Some("0"),
            "the visible total must not count another user's private plugin"
        );
        let hidden = retrieve_plugin(&service, 7, 0, 43, "owner-only")
            .await
            .expect_err("a private plugin is not readable by another user");
        assert!(
            format!("{hidden:?}").contains("status: 404"),
            "expected a 404 problem, got {hidden:?}"
        );
    }

    #[tokio::test]
    async fn catalog_scopes_organization_plugins_to_the_callers_organization() {
        let repository = sdkwork_intelligence_plugins_service::InMemoryPluginRepository::default();
        seed(
            &repository,
            7,
            scoped_plugin("org-17-tool", PluginVisibility::Organization, 17, 0),
        )
        .await;
        let service = sdkwork_intelligence_plugins_service::PluginsService::new(repository);

        // Every caller inside organization 17 sees it, whatever their user id.
        for user_id in [0, 99] {
            let page = list_plugins(&service, 7, 17, user_id, &SdkWorkListQuery::default())
                .await
                .expect("same-organization catalog");
            assert_eq!(keys(&page.items), vec!["org-17-tool"]);
            assert_eq!(page.page_info.total_items.as_deref(), Some("1"));
        }

        // Another organization, including the tenant-level `0` sentinel, does
        // not see it.
        for (organization_id, user_id) in [(0, 0), (18, 42)] {
            let page = list_plugins(
                &service,
                7,
                organization_id,
                user_id,
                &SdkWorkListQuery::default(),
            )
            .await
            .expect("other-organization catalog");
            assert!(
                page.items.is_empty(),
                "organization {organization_id} must not see another organization's plugin"
            );
            assert_eq!(page.page_info.total_items.as_deref(), Some("0"));
            let hidden = retrieve_plugin(&service, 7, organization_id, user_id, "org-17-tool")
                .await
                .expect_err("an organization plugin is not readable by another organization");
            assert!(format!("{hidden:?}").contains("status: 404"));
        }

        // The admin surface stays tenant-wide.
        let admin = service
            .get_plugin(7, 17, "org-17-tool")
            .await
            .expect("admin reads the organization plugin");
        assert_eq!(admin.organization_id, 17);
    }

    #[tokio::test]
    async fn catalog_lists_tenant_and_public_plugins_for_every_caller() {
        let repository = sdkwork_intelligence_plugins_service::InMemoryPluginRepository::default();
        seed(
            &repository,
            7,
            scoped_plugin("tenant-plugin", PluginVisibility::Tenant, 0, 0),
        )
        .await;
        seed(
            &repository,
            7,
            scoped_plugin("public-plugin", PluginVisibility::Public, 0, 0),
        )
        .await;
        let service = sdkwork_intelligence_plugins_service::PluginsService::new(repository);

        for (organization_id, user_id) in [(0, 0), (17, 42), (18, 99)] {
            let page = list_plugins(
                &service,
                7,
                organization_id,
                user_id,
                &SdkWorkListQuery::default(),
            )
            .await
            .expect("catalog page");
            assert_eq!(
                sorted_keys(&page.items),
                vec!["public-plugin".to_string(), "tenant-plugin".to_string()],
                "tenant/public plugins are visible to every caller of the tenant"
            );
            assert_eq!(page.page_info.total_items.as_deref(), Some("2"));
        }
    }

    #[tokio::test]
    async fn catalog_retrieve_404s_hidden_plugins_while_admin_reads_them() {
        let repository = sdkwork_intelligence_plugins_service::InMemoryPluginRepository::default();
        seed(
            &repository,
            7,
            scoped_plugin("private-tool", PluginVisibility::Private, 0, 42),
        )
        .await;
        let mut draft = plugin("draft-tool", Some("code-development"), &[]);
        draft.lifecycle_status = PluginLifecycleStatus::Draft;
        seed(&repository, 7, draft).await;
        let service = sdkwork_intelligence_plugins_service::PluginsService::new(repository);

        // Another user cannot retrieve the private plugin by key...
        let private_hidden = retrieve_plugin(&service, 7, 0, 43, "private-tool")
            .await
            .expect_err("a private plugin 404s for another user");
        assert!(format!("{private_hidden:?}").contains("status: 404"));

        // ...and the catalog also 404s an unpublished draft.
        let draft_hidden = retrieve_plugin(&service, 7, 0, 0, "draft-tool")
            .await
            .expect_err("a draft plugin 404s on the catalog");
        assert!(format!("{draft_hidden:?}").contains("status: 404"));

        // The admin repository read keeps both rows unscoped.
        for key in ["private-tool", "draft-tool"] {
            let admin = service
                .get_plugin(7, 0, key)
                .await
                .expect("admin reads the hidden plugin");
            assert_eq!(admin.plugin_key, key);
        }
    }

    #[tokio::test]
    async fn catalog_list_and_retrieve_carry_the_stored_install_targets_and_children() {
        let repository = sdkwork_intelligence_plugins_service::InMemoryPluginRepository::default();
        let mut record = plugin("dsh-pet", Some("fun"), &[]);
        record.catalog_provider = "dsh-market".to_string();
        record.catalog_url = Some("https://github.com/example/dsh-pet".to_string());
        record.catalog_page_url = Some("https://awesome-dsh-plugin.com/p/example/dsh-pet/".to_string());
        record.owner_login = Some("example".to_string());
        record.stars_count = 73;
        record.downloads_count = 117_679;
        record.is_deprecated = false;
        // Ranked the way the repository hydrates them: default target first,
        // then the remaining targets by source priority.
        record.install_targets = vec![
            PluginInstallTarget {
                kind: "registry".to_string(),
                spec: "@example/dsh-pet@0.4.21".to_string(),
                package_name: Some("@example/dsh-pet".to_string()),
                package_version: Some("0.4.21".to_string()),
                is_default: true,
            },
            PluginInstallTarget {
                kind: "git".to_string(),
                spec: "git+https://github.com/example/dsh-pet.git".to_string(),
                package_name: None,
                package_version: None,
                is_default: false,
            },
        ];
        record.install_target = record.install_targets.first().cloned();
        record.media = vec![
            PluginMedia {
                kind: "icon".to_string(),
                url: "https://raw.githubusercontent.com/example/dsh-pet/main/icon.png".to_string(),
                sort_order: 0,
            },
            PluginMedia {
                kind: "screenshot".to_string(),
                url: "https://raw.githubusercontent.com/example/dsh-pet/main/shot-1.png".to_string(),
                sort_order: 1,
            },
        ];
        record.capabilities = vec!["network".to_string(), "fs-read".to_string()];
        record.capability_red_lines = vec!["reads credentials and calls the network".to_string()];
        seed(&repository, 7, record).await;
        let service = sdkwork_intelligence_plugins_service::PluginsService::new(repository);

        let page = list_plugins(&service, 7, 0, 0, &SdkWorkListQuery::default())
            .await
            .expect("catalog page");
        let listed = page.items.first().expect("one catalog record");
        let default_target = listed.install_target.as_ref().expect("default install target");
        assert_eq!(default_target.kind, "registry");
        assert_eq!(default_target.spec, "@example/dsh-pet@0.4.21");
        assert_eq!(default_target.package_version.as_deref(), Some("0.4.21"));
        assert_eq!(listed.install_targets.len(), 2);
        assert_eq!(
            listed
                .install_targets
                .iter()
                .map(|target| target.kind.as_str())
                .collect::<Vec<_>>(),
            vec!["registry", "git"],
            "install targets keep their ranked order in the response"
        );
        assert_eq!(listed.media.len(), 2);
        assert_eq!(listed.capabilities, vec!["network", "fs-read"]);
        assert_eq!(
            listed.capability_red_lines,
            vec!["reads credentials and calls the network"]
        );
        assert_eq!(listed.catalog_provider, "dsh-market");
        assert_eq!(listed.stars_count, 73);
        assert_eq!(listed.downloads_count, 117_679);

        let retrieved = retrieve_plugin(&service, 7, 0, 0, "dsh-pet")
            .await
            .expect("catalog retrieve");
        assert_eq!(retrieved.item.install_target, listed.install_target);
        assert_eq!(retrieved.item.install_targets, listed.install_targets);
        assert_eq!(retrieved.item.media, listed.media);
        assert_eq!(retrieved.item.capabilities, listed.capabilities);
        assert_eq!(retrieved.item.capability_red_lines, listed.capability_red_lines);
    }

    fn featured_shelf(code: &str, kind: &str, members: &[&str]) -> FeaturedShelfRecord {
        FeaturedShelfRecord {
            id: "1".to_string(),
            uuid: code.to_string(),
            shelf_code: code.to_string(),
            scope: "plugin".to_string(),
            kind: kind.to_string(),
            title: code.to_string(),
            description: None,
            title_locales: serde_json::json!({}),
            description_locales: serde_json::json!({}),
            artwork_url: None,
            sort_order: 10,
            items: members
                .iter()
                .enumerate()
                .map(|(index, key)| FeaturedShelfItemRecord {
                    item_key: (*key).to_string(),
                    sort_order: index as i32 * 10,
                    install_with_collection: true,
                    display_name: None,
                    display_description: None,
                })
                .collect(),
        }
    }

    #[tokio::test]
    async fn featured_shelves_come_back_for_the_asked_scope() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsRepository, PluginsService,
        };

        let repository = InMemoryPluginRepository::default();
        repository.seed_featured_shelves(
            7,
            "plugin",
            vec![
                featured_shelf("editor-picks", "collection", &["alpha", "beta"]),
                featured_shelf("web-search", "item", &["gamma"]),
            ],
        );
        // Only `alpha` resolves to a catalog-visible plugin; `beta`/`gamma`
        // have no catalog row, so the app surface drops them from the shelf
        // instead of leaking keys the market cannot open.
        repository
            .create_plugin(7, 1, plugin("alpha", None, &[]))
            .await
            .expect("seed visible plugin");
        let service = PluginsService::new(repository);

        let page = list_featured_shelves(&service, 7, 0, 0, "plugin", &[])
            .await
            .expect("list featured shelves");
        assert_eq!(
            page.items.len(),
            1,
            "a shelf whose members are all filtered out is hidden instead of leaking an empty shelf"
        );
        assert_eq!(page.items[0].shelf_code, "editor-picks");
        assert_eq!(page.items[0].items.len(), 1);
        assert_eq!(page.items[0].items[0].item_key, "alpha");
        assert_eq!(page.page_info.total_items.as_deref(), Some("1"));
        assert_eq!(page.page_info.has_more, Some(false));

        // Another catalog's scope does not borrow this one's curation.
        let skills = list_featured_shelves(&service, 7, 0, 0, "skill", &[])
            .await
            .expect("list skill shelves");
        assert!(skills.items.is_empty());
    }

    #[tokio::test]
    async fn role_policy_update_changes_the_next_catalog_read_immediately() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsService,
        };

        let repository = InMemoryPluginRepository::default();
        seed(&repository, 7, plugin("open", Some("code-development"), &[])).await;
        seed(
            &repository,
            7,
            plugin("finance", Some("code-development"), &["org_finance"]),
        )
        .await;
        let service = PluginsService::new(repository);
        let query = SdkWorkListQuery::default();

        // Before the admin turns restriction on, grants do not narrow the
        // marketplace: every caller sees both records.
        let before = list_plugins_with_roles(&service, 7, 0, 0, &query, &[])
            .await
            .expect("catalog before policy update");
        assert_eq!(sorted_keys(&before.items), vec!["finance", "open"]);
        assert_eq!(before.page_info.total_items.as_deref(), Some("2"));

        // The policy write through the service must be visible to the very next
        // read in the same process: no TTL or stale cache may keep the old
        // disabled policy open.
        let updated = service
            .update_visibility_policy(7, 0, true, 1, 99)
            .await
            .expect("enable role restriction");
        assert!(updated.role_restriction_enabled);
        let stored = service
            .get_visibility_policy(7, 0)
            .await
            .expect("read the stored policy");
        assert!(stored.role_restriction_enabled);
        assert_eq!(stored.version, updated.version);

        let no_roles = list_plugins_with_roles(&service, 7, 0, 0, &query, &[])
            .await
            .expect("catalog with no viewer roles");
        assert_eq!(sorted_keys(&no_roles.items), vec!["open"]);
        assert_eq!(no_roles.page_info.total_items.as_deref(), Some("1"));

        let matched = list_plugins_with_roles(&service, 7, 0, 0, &query, &roles(&["org_finance"]))
            .await
            .expect("catalog with the granted role");
        assert_eq!(sorted_keys(&matched.items), vec!["finance", "open"]);
        assert_eq!(matched.page_info.total_items.as_deref(), Some("2"));

        let unmatched = list_plugins_with_roles(&service, 7, 0, 0, &query, &roles(&["org_admin"]))
            .await
            .expect("catalog with an unrelated role");
        assert_eq!(sorted_keys(&unmatched.items), vec!["open"]);
        assert_eq!(unmatched.page_info.total_items.as_deref(), Some("1"));

        // Turning restriction off is equally immediate.
        service
            .update_visibility_policy(7, 0, false, updated.version, 99)
            .await
            .expect("disable role restriction");
        let reopened = list_plugins_with_roles(&service, 7, 0, 0, &query, &[])
            .await
            .expect("catalog after disabling the policy");
        assert_eq!(sorted_keys(&reopened.items), vec!["finance", "open"]);
        assert_eq!(reopened.page_info.total_items.as_deref(), Some("2"));
    }

    fn shelf_access(
        code: &str,
        members: &[&str],
        visibility: PluginVisibility,
        organization_id: u64,
        owner_user_id: u64,
        roles: &[&str],
    ) -> sdkwork_intelligence_plugins_service::FeaturedShelfAccessRecord {
        sdkwork_intelligence_plugins_service::FeaturedShelfAccessRecord {
            shelf: featured_shelf(code, "collection", members),
            visibility,
            organization_id,
            owner_user_id,
            allowed_role_codes: roles.iter().map(|role| role.to_string()).collect(),
        }
    }

    #[tokio::test]
    async fn featured_shelf_own_roles_and_member_visibility_both_apply() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsService,
        };

        let repository = InMemoryPluginRepository::default();
        seed(&repository, 7, plugin("open-plugin", Some("code-development"), &[])).await;
        seed(
            &repository,
            7,
            plugin("finance-plugin", Some("code-development"), &["org_finance"]),
        )
        .await;
        repository.seed_featured_shelves_with_access(
            7,
            "plugin",
            vec![
                shelf_access(
                    "finance-shelf",
                    &["finance-plugin"],
                    PluginVisibility::Public,
                    0,
                    0,
                    &["org_finance"],
                ),
                shelf_access(
                    "open-shelf",
                    &["open-plugin", "finance-plugin"],
                    PluginVisibility::Public,
                    0,
                    0,
                    &[],
                ),
            ],
        );
        let service = PluginsService::new(repository);

        // Policy disabled: the shelf role grants are ignored, just like plugin
        // grants, so a no-role viewer still sees both shelves and all members.
        let unrestricted = list_featured_shelves(&service, 7, 0, 0, "plugin", &[])
            .await
            .expect("shelves with the policy disabled");
        assert_eq!(
            sorted_keys_from_shelves(&unrestricted.items),
            vec!["finance-shelf", "open-shelf"]
        );
        let open = unrestricted
            .items
            .iter()
            .find(|shelf| shelf.shelf_code == "open-shelf")
            .expect("the open shelf");
        assert_eq!(open.items.len(), 2, "disabled policy ignores member grants too");

        service
            .update_visibility_policy(7, 0, true, 1, 1)
            .await
            .expect("enable role restriction");

        // No viewer roles: the shelf restricted to org_finance disappears with
        // its title/member keys, and the open shelf only shows its open member.
        let no_roles = list_featured_shelves(&service, 7, 0, 0, "plugin", &[])
            .await
            .expect("shelves with no viewer roles");
        assert_eq!(
            sorted_keys_from_shelves(&no_roles.items),
            vec!["open-shelf"]
        );
        assert_eq!(no_roles.items[0].items.len(), 1);
        assert_eq!(no_roles.items[0].items[0].item_key, "open-plugin");
        assert_eq!(no_roles.page_info.total_items.as_deref(), Some("1"));

        // An unrelated role gets the same narrowed result.
        let unrelated = list_featured_shelves(&service, 7, 0, 0, "plugin", &roles(&["org_admin"]))
            .await
            .expect("shelves with an unrelated role");
        assert_eq!(
            sorted_keys_from_shelves(&unrelated.items),
            vec!["open-shelf"]
        );
        assert_eq!(unrelated.items[0].items.len(), 1);
        assert_eq!(unrelated.page_info.total_items.as_deref(), Some("1"));

        // The matching finance role sees its own shelf and the restricted
        // member inside the open shelf, with the total matching the visible set.
        let finance = list_featured_shelves(&service, 7, 0, 0, "plugin", &roles(&["org_finance"]))
            .await
            .expect("shelves with the granted role");
        assert_eq!(
            sorted_keys_from_shelves(&finance.items),
            vec!["finance-shelf", "open-shelf"]
        );
        let open = finance
            .items
            .iter()
            .find(|shelf| shelf.shelf_code == "open-shelf")
            .expect("the open shelf");
        assert_eq!(
            open.items
                .iter()
                .map(|item| item.item_key.as_str())
                .collect::<Vec<_>>(),
            vec!["open-plugin", "finance-plugin"]
        );
        assert_eq!(finance.page_info.total_items.as_deref(), Some("2"));
    }

    #[tokio::test]
    async fn featured_shelf_own_audience_visibility_scopes_the_shelf() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsService,
        };

        let repository = InMemoryPluginRepository::default();
        seed(&repository, 7, plugin("visible", Some("code-development"), &[])).await;
        repository.seed_featured_shelves_with_access(
            7,
            "plugin",
            vec![
                shelf_access(
                    "public-shelf",
                    &["visible"],
                    PluginVisibility::Public,
                    0,
                    0,
                    &[],
                ),
                shelf_access(
                    "org-shelf",
                    &["visible"],
                    PluginVisibility::Organization,
                    7,
                    0,
                    &[],
                ),
                shelf_access(
                    "private-shelf",
                    &["visible"],
                    PluginVisibility::Private,
                    0,
                    42,
                    &[],
                ),
            ],
        );
        let service = PluginsService::new(repository);

        let org_member = list_featured_shelves(&service, 7, 7, 1, "plugin", &[])
            .await
            .expect("organization member shelves");
        assert_eq!(
            sorted_keys_from_shelves(&org_member.items),
            vec!["org-shelf", "public-shelf"]
        );
        assert_eq!(org_member.page_info.total_items.as_deref(), Some("2"));

        let owner = list_featured_shelves(&service, 7, 0, 42, "plugin", &[])
            .await
            .expect("private shelf owner");
        assert_eq!(
            sorted_keys_from_shelves(&owner.items),
            vec!["private-shelf", "public-shelf"]
        );

        let outsider = list_featured_shelves(&service, 7, 8, 99, "plugin", &[])
            .await
            .expect("unrelated organization and user");
        assert_eq!(
            sorted_keys_from_shelves(&outsider.items),
            vec!["public-shelf"]
        );
        assert_eq!(outsider.page_info.total_items.as_deref(), Some("1"));
    }

    #[tokio::test]
    async fn featured_shelf_with_no_visible_members_is_hidden_but_admin_keeps_it() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsService,
        };

        let repository = InMemoryPluginRepository::default();
        seed(
            &repository,
            7,
            plugin("finance-plugin", Some("code-development"), &["org_finance"]),
        )
        .await;
        repository.seed_featured_shelves(7, "plugin", vec![
            featured_shelf("only-hidden", "item", &["finance-plugin"]),
        ]);
        let service = PluginsService::new(repository);
        service
            .update_visibility_policy(7, 0, true, 1, 1)
            .await
            .expect("enable role restriction");

        let no_roles = list_featured_shelves(&service, 7, 0, 0, "plugin", &[])
            .await
            .expect("app shelves with no viewer roles");
        assert!(no_roles.items.is_empty());
        assert_eq!(no_roles.page_info.total_items.as_deref(), Some("0"));
        assert_eq!(no_roles.page_info.total_pages, Some(0));

        // The admin read is the full curation, never the consumer filter: the
        // shelf and its hidden member stay editable.
        let admin = service
            .list_featured_shelves(7, 0, "plugin")
            .await
            .expect("admin shelves");
        assert_eq!(admin.len(), 1);
        assert_eq!(admin[0].items.len(), 1);
        assert_eq!(admin[0].items[0].item_key, "finance-plugin");
    }

    #[tokio::test]
    async fn catalog_total_pages_and_empty_pages_follow_role_and_audience_filters() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsService,
        };

        let repository = InMemoryPluginRepository::default();
        seed(&repository, 7, plugin("open", Some("code-development"), &[])).await;
        seed(
            &repository,
            7,
            plugin("finance", Some("code-development"), &["org_finance"]),
        )
        .await;
        let mut org_only = scoped_plugin(
            "org-7",
            PluginVisibility::Organization,
            7,
            0,
        );
        org_only.category_code = Some("code-development".to_string());
        seed(&repository, 7, org_only).await;
        let mut mine = scoped_plugin("mine", PluginVisibility::Private, 7, 42);
        mine.category_code = Some("code-development".to_string());
        seed(&repository, 7, mine).await;
        let service = PluginsService::new(repository);
        service
            .update_visibility_policy(7, 7, true, 1, 1)
            .await
            .expect("enable role restriction");

        // Caller org 7 / user 42 / role org_finance: open, finance, org-7 and
        // its own private row are visible; total and pages count all four.
        let first = list_plugins_with_roles(
            &service,
            7,
            7,
            42,
            &paged_query(1, 2, Some("code-development")),
            &roles(&["org_finance"]),
        )
        .await
        .expect("first role-filtered page");
        assert_eq!(first.items.len(), 2);
        assert_eq!(first.page_info.total_items.as_deref(), Some("4"));
        assert_eq!(first.page_info.total_pages, Some(2));
        assert_eq!(first.page_info.has_more, Some(true));

        let second = list_plugins_with_roles(
            &service,
            7,
            7,
            42,
            &paged_query(2, 2, Some("code-development")),
            &roles(&["org_finance"]),
        )
        .await
        .expect("second role-filtered page");
        assert_eq!(second.items.len(), 2);
        assert_eq!(second.page_info.total_items.as_deref(), Some("4"));
        assert_eq!(second.page_info.has_more, Some(false));

        // A page past the end is empty but still reports the filtered total.
        let empty = list_plugins_with_roles(
            &service,
            7,
            7,
            42,
            &paged_query(3, 2, Some("code-development")),
            &roles(&["org_finance"]),
        )
        .await
        .expect("empty page beyond the filtered tail");
        assert!(empty.items.is_empty());
        assert_eq!(empty.page_info.total_items.as_deref(), Some("4"));
        assert_eq!(empty.page_info.total_pages, Some(2));
        assert_eq!(empty.page_info.has_more, Some(false));

        // A no-role caller in organization 7, user 1 sees only the open and
        // organization rows: total is 2, never the tenant-wide state count.
        let no_roles = list_plugins_with_roles(
            &service,
            7,
            7,
            1,
            &paged_query(1, 20, Some("code-development")),
            &[],
        )
        .await
        .expect("no-role audience-filtered page");
        assert_eq!(sorted_keys(&no_roles.items), vec!["open", "org-7"]);
        assert_eq!(no_roles.page_info.total_items.as_deref(), Some("2"));
        assert_eq!(no_roles.page_info.total_pages, Some(1));
    }

    #[tokio::test]
    async fn app_query_role_codes_cannot_widen_the_policy_result() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsService,
        };

        let repository = InMemoryPluginRepository::default();
        seed(&repository, 7, plugin("open", Some("code-development"), &[])).await;
        seed(
            &repository,
            7,
            plugin("finance", Some("code-development"), &["org_finance"]),
        )
        .await;
        let service = PluginsService::new(repository);
        service
            .update_visibility_policy(7, 0, true, 1, 1)
            .await
            .expect("enable role restriction");

        let forged = SdkWorkListQuery {
            catalog: CatalogViewQuery {
                category_code: Some("code-development".to_string()),
                role_codes: Some("org_finance".to_string()),
            },
            ..Default::default()
        };
        let page = list_plugins_with_roles(&service, 7, 0, 0, &forged, &[])
            .await
            .expect("catalog with a forged query role");
        assert_eq!(
            sorted_keys(&page.items),
            vec!["open"],
            "the request role_codes filter must not substitute for server IAM roles"
        );
        assert_eq!(page.page_info.total_items.as_deref(), Some("1"));
    }

    fn sorted_keys_from_shelves(
        items: &[FeaturedShelfRecord],
    ) -> Vec<&str> {
        let mut keys = items
            .iter()
            .map(|item| item.shelf_code.as_str())
            .collect::<Vec<_>>();
        keys.sort_unstable();
        keys
    }

    #[tokio::test]
    async fn featured_shelves_reject_an_unknown_scope() {
        use sdkwork_intelligence_plugins_service::{
            InMemoryPluginRepository, PluginsRepository, PluginsService,
        };

        let service = PluginsService::new(InMemoryPluginRepository::default());
        let error = list_featured_shelves(&service, 7, 0, 0, "widget", &[]).await;
        assert!(error.is_err(), "an unknown scope is a caller mistake");
    }

}
