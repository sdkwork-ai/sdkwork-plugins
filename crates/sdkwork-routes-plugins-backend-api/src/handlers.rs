//! Handler-facing helpers re-exported by the crate root. Business logic lives
//! in the service crate; these thin wrappers keep the HTTP layer declarative.

use sdkwork_featured_contract::{FeaturedShelfItemRecord, FeaturedShelfRecord};
use sdkwork_intelligence_plugins_service::{
    CreatePluginCategoryCommand, MovePluginCategoryCommand, PluginsService,
    UpdatePluginCategoryCommand,
};
use sdkwork_plugins_contract::{
    ApplyCategoryTemplateCommand, ApplyDataTemplateCommand, CategoryTemplateApplyResult,
    CategoryTemplateCatalog, DataTemplateApplyResult, DataTemplateCatalog, PluginCategoryRecord,
    PluginLifecycleStatus, PluginRecord, PluginSummary, PublicMarketPublicationRecord,
};
use sdkwork_utils_rust::{SdkWorkCommandData, SdkWorkPageData, SdkWorkResourceData};

use crate::list_query::{PluginSummaryQuery, SdkWorkListQuery};
use crate::response::{item_data, page_data_from_total, ApiResult};

/// Blank category record in the shape the service expects on upsert.
pub fn default_category_record(category_code: String, name: String) -> PluginCategoryRecord {
    PluginCategoryRecord {
        id: 0,
        uuid: String::new(),
        organization_id: 0,
        category_code,
        name,
        description: None,
        name_locales: serde_json::json!({}),
        description_locales: serde_json::json!({}),
        parent_id: 0,
        sort_order: 0,
        icon_ref: None,
        tags: Vec::new(),
        attributes: std::collections::BTreeMap::new(),
        lifecycle_status: sdkwork_plugins_contract::PluginLifecycleStatus::Active,
        version: 0,
        created_at: String::new(),
        updated_at: String::new(),
    }
}

/// Blank plugin record in the shape the service expects on create.
pub fn default_plugin_record(
    plugin_key: String,
    name: String,
    implementation_type: sdkwork_plugins_contract::PluginImplementationType,
    visibility: sdkwork_plugins_contract::PluginVisibility,
) -> PluginRecord {
    PluginRecord {
        id: 0,
        uuid: String::new(),
        organization_id: 0,
        owner_user_id: 0,
        plugin_key,
        name,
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
        category_code: None,
        version_label: "0.0.1".to_string(),
        provider: None,
        implementation_type,
        visibility,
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
        install_status: sdkwork_plugins_contract::PluginInstallStatus::Available,
        tags: vec![],
        allowed_role_codes: vec![],
        lifecycle_status: sdkwork_plugins_contract::PluginLifecycleStatus::Active,
        version: 0,
        created_at: String::new(),
        updated_at: String::new(),
    }
}

pub async fn list_categories<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<PluginCategoryRecord>> {
    query.validate()?;
    // The store filters, orders and counts before it cuts the page; the total
    // is the admin inventory size rather than the page length.
    let lifecycle_status = query.lifecycle_status_filter()?;
    let (limit, offset) = page_window(query);
    let (items, total) = service
        .list_categories_page(
            tenant_id,
            organization_id,
            &query.catalog_filter(),
            query.search_keyword(),
            lifecycle_status,
            limit,
            offset,
        )
        .await?;
    Ok(page_data_from_total(items, total, query))
}

/// Public-market plugin category page for the admin import picker.
pub async fn list_public_categories<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<PluginCategoryRecord>> {
    query.validate()?;
    let lifecycle_status = query.lifecycle_status_filter()?;
    let (limit, offset) = page_window(query);
    let (items, total) = service
        .list_public_categories_page(
            tenant_id,
            &query.catalog_filter(),
            query.search_keyword(),
            lifecycle_status,
            limit,
            offset,
        )
        .await?;
    Ok(page_data_from_total(items, total, query))
}

/// Clone one public-market plugin category (with its public ancestor chain)
/// into the caller's organization.
pub async fn import_public_category<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    category_code: &str,
) -> ApiResult<SdkWorkResourceData<PluginCategoryRecord>> {
    let category = service
        .import_public_category(tenant_id, organization_id, operator_id, category_code)
        .await?;
    Ok(item_data(category))
}

/// Backend-maintained industry category template catalog.
pub async fn retrieve_category_templates<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
) -> ApiResult<SdkWorkResourceData<CategoryTemplateCatalog>> {
    Ok(item_data(service.list_category_templates()))
}

/// Initializes one backend-maintained industry category template into the
/// caller's exact login scope.
pub async fn apply_category_template<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    template_code: &str,
    command: ApplyCategoryTemplateCommand,
) -> ApiResult<SdkWorkResourceData<CategoryTemplateApplyResult>> {
    let result = service
        .apply_category_template(
            tenant_id,
            organization_id,
            operator_id,
            template_code,
            command.locale.as_deref(),
        )
        .await?;
    Ok(item_data(result))
}

/// Backend-maintained industry data template catalog.
pub async fn retrieve_data_templates<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
) -> ApiResult<SdkWorkResourceData<DataTemplateCatalog>> {
    Ok(item_data(service.list_data_templates()))
}

/// Initializes one backend-maintained industry data template into the
/// caller's exact login scope after the required categories exist.
pub async fn apply_data_template<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    template_code: &str,
    command: ApplyDataTemplateCommand,
) -> ApiResult<SdkWorkResourceData<DataTemplateApplyResult>> {
    let result = service
        .apply_data_template(
            tenant_id,
            organization_id,
            operator_id,
            template_code,
            command.locale.as_deref(),
        )
        .await?;
    Ok(item_data(result))
}

/// `(limit, offset)` window handed to the store paged query.
fn page_window(query: &SdkWorkListQuery) -> (i64, i64) {
    let limit = i64::from(query.effective_page_size());
    let offset = (i64::from(query.effective_page()) - 1) * limit;
    (limit, offset)
}

pub async fn upsert_featured_shelf<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    command: sdkwork_intelligence_plugins_service::UpsertFeaturedShelfCommand,
) -> ApiResult<SdkWorkResourceData<FeaturedShelfRecord>> {
    let shelf = service
        .upsert_featured_shelf(tenant_id, organization_id, operator_id, &command)
        .await?;
    Ok(item_data(shelf))
}

pub async fn delete_featured_shelf<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    scope: &str,
    shelf_code: &str,
) -> ApiResult<()> {
    service
        .delete_featured_shelf(tenant_id, organization_id, scope, shelf_code)
        .await?;
    Ok(())
}

pub async fn create_category<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    command: CreatePluginCategoryCommand,
) -> ApiResult<SdkWorkResourceData<PluginCategoryRecord>> {
    let created = service
        .create_category(tenant_id, organization_id, operator_id, command)
        .await?;
    Ok(item_data(created))
}

pub async fn update_category<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    category_code: &str,
    command: UpdatePluginCategoryCommand,
) -> ApiResult<SdkWorkResourceData<PluginCategoryRecord>> {
    let updated = service
        .update_category(
            tenant_id,
            organization_id,
            operator_id,
            category_code,
            command,
        )
        .await?;
    Ok(item_data(updated))
}

pub async fn delete_category<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    category_code: &str,
) -> ApiResult<()> {
    service
        .delete_category(tenant_id, organization_id, operator_id, category_code)
        .await?;
    Ok(())
}

/// Registry move accepted: the command payload carries no full resource body.
pub async fn move_category<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    category_code: &str,
    command: MovePluginCategoryCommand,
) -> ApiResult<SdkWorkCommandData> {
    service
        .move_category(
            tenant_id,
            organization_id,
            operator_id,
            category_code,
            command,
        )
        .await?;
    Ok(SdkWorkCommandData::accepted())
}

pub async fn list_plugins<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<PluginRecord>> {
    query.validate()?;
    let lifecycle_status = query.lifecycle_status_filter()?;
    let (limit, offset) = page_window(query);
    let (items, total) = service
        .list_plugins_page(
            tenant_id,
            organization_id,
            &query.catalog_filter(),
            query.search_keyword(),
            lifecycle_status,
            limit,
            offset,
        )
        .await?;
    Ok(page_data_from_total(items, total, query))
}

/// Public-market plugin page for the admin import picker.
pub async fn list_public_plugins<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<PluginRecord>> {
    query.validate()?;
    let (limit, offset) = page_window(query);
    let (items, total) = service
        .list_public_plugins_page(
            tenant_id,
            &query.catalog_filter(),
            query.search_keyword(),
            limit,
            offset,
        )
        .await?;
    Ok(page_data_from_total(items, total, query))
}

/// Clone one public-market plugin into the caller's organization.
pub async fn import_public_plugin<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    plugin_key: &str,
) -> ApiResult<SdkWorkResourceData<PluginRecord>> {
    let plugin = service
        .import_public_plugin(tenant_id, organization_id, operator_id, plugin_key)
        .await?;
    Ok(item_data(plugin))
}

/// Publish one organization-owned plugin to the tenant-global public market.
pub async fn publish_public_plugin<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    plugin_key: &str,
) -> ApiResult<SdkWorkResourceData<PublicMarketPublicationRecord>> {
    let publication = service
        .publish_public_plugin(tenant_id, organization_id, operator_id, plugin_key)
        .await?;
    Ok(item_data(publication))
}

/// Unpublish one organization-owned plugin from the public market.
pub async fn unpublish_public_plugin<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    plugin_key: &str,
) -> ApiResult<sdkwork_utils_rust::SdkWorkCommandData> {
    service
        .unpublish_public_plugin(tenant_id, organization_id, plugin_key)
        .await?;
    Ok(sdkwork_utils_rust::SdkWorkCommandData::accepted())
}

/// Active public-market publications of the caller organization's plugins.
pub async fn list_public_plugin_publications<
    R: sdkwork_intelligence_plugins_service::PluginsRepository,
>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
) -> ApiResult<SdkWorkPageData<PublicMarketPublicationRecord>> {
    let publications = service
        .list_public_plugin_publications(tenant_id, organization_id)
        .await?;
    let total = i64::try_from(publications.len()).unwrap_or(i64::MAX);
    Ok(SdkWorkPageData {
        items: publications,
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

/// Tenant-and-organization-scoped counts over every plugin row matching the
/// list filters, independent of any page window.
pub async fn summarize_plugins<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    query: &PluginSummaryQuery,
) -> ApiResult<PluginSummary> {
    let lifecycle_status = query.lifecycle_status_filter()?;
    Ok(service
        .summarize_plugins(
            tenant_id,
            organization_id,
            &query.catalog_filter(),
            query.search_keyword(),
            lifecycle_status,
        )
        .await?)
}

pub async fn create_plugin<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    command: sdkwork_intelligence_plugins_service::CreatePluginCommand,
) -> ApiResult<SdkWorkResourceData<PluginRecord>> {
    let created = service
        .create_plugin(tenant_id, organization_id, operator_id, command)
        .await?;
    Ok(item_data(created))
}

pub async fn update_plugin<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    plugin_key: &str,
    command: sdkwork_intelligence_plugins_service::UpdatePluginCommand,
) -> ApiResult<SdkWorkResourceData<PluginRecord>> {
    let updated = service
        .update_plugin(tenant_id, organization_id, operator_id, plugin_key, command)
        .await?;
    Ok(item_data(updated))
}

pub async fn delete_plugin<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    plugin_key: &str,
) -> ApiResult<()> {
    service
        .delete_plugin(tenant_id, organization_id, plugin_key)
        .await?;
    Ok(())
}

/// Outcome of a tenant-wide bulk status flip: how many rows moved, from
/// which status, to which status. `updated_count = 0` means the tenant had
/// nothing at the source status (the command is idempotent by construction).
#[derive(Debug, serde::Serialize)]
pub struct BulkSetStatusResult {
    pub updated_count: u64,
    pub source_status: PluginLifecycleStatus,
    pub target_status: PluginLifecycleStatus,
}

fn bulk_result(
    target_status: PluginLifecycleStatus,
    updated_count: u64,
) -> ApiResult<BulkSetStatusResult> {
    let source_status = target_status.bulk_source_status().ok_or_else(|| {
        crate::response::ApiProblem::bad_request(
            "target lifecycleStatus must be active or disabled",
        )
    })?;
    Ok(BulkSetStatusResult {
        updated_count,
        source_status,
        target_status,
    })
}

/// Tenant-wide bulk plugin enable/disable in one store statement.
pub async fn set_plugins_status<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    target_status: PluginLifecycleStatus,
    category_code: Option<&str>,
) -> ApiResult<BulkSetStatusResult> {
    let updated_count = service
        .set_plugins_status(
            tenant_id,
            organization_id,
            operator_id,
            target_status,
            category_code,
        )
        .await?;
    bulk_result(target_status, updated_count)
}

/// Tenant-wide bulk category enable/disable, scoped to the caller's tenant.
pub async fn set_categories_status<R: sdkwork_intelligence_plugins_service::PluginsRepository>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    target_status: PluginLifecycleStatus,
) -> ApiResult<BulkSetStatusResult> {
    let updated_count = service
        .set_categories_status(tenant_id, organization_id, operator_id, target_status)
        .await?;
    bulk_result(target_status, updated_count)
}

/// Admin featured-shelf listing: curation only, with every member kept —
/// including placements whose plugin is currently disabled, so an editor
/// round-trip never silently drops them. The app surface applies the
/// catalog-visibility gate on top of the same store read.
pub async fn list_featured_shelves_admin<
    R: sdkwork_intelligence_plugins_service::PluginsRepository,
>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    scope: &str,
) -> ApiResult<SdkWorkPageData<FeaturedShelfRecord>> {
    let shelves = service
        .list_featured_shelves(tenant_id, organization_id, scope)
        .await?;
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

/// Public-market featured shelves of one scope (tenant-global tier) for the
/// admin import picker, with keyword filtering and offset paging.
pub async fn list_public_featured_shelves<
    R: sdkwork_intelligence_plugins_service::PluginsRepository,
>(
    service: &PluginsService<R>,
    tenant_id: u64,
    scope: &str,
    query: &SdkWorkListQuery,
) -> ApiResult<SdkWorkPageData<FeaturedShelfRecord>> {
    query.validate()?;
    let mut shelves = service
        .list_public_featured_shelves(tenant_id, scope)
        .await?;
    if let Some(keyword) = query.search_keyword() {
        let keyword = keyword.to_lowercase();
        shelves.retain(|shelf| {
            shelf.title.to_lowercase().contains(&keyword)
                || shelf.shelf_code.to_lowercase().contains(&keyword)
                || shelf
                    .description
                    .as_deref()
                    .is_some_and(|description| description.to_lowercase().contains(&keyword))
        });
    }
    let total = i64::try_from(shelves.len()).unwrap_or(i64::MAX);
    let (limit, offset) = page_window(query);
    let offset = usize::try_from(offset).unwrap_or(usize::MAX);
    let limit = usize::try_from(limit).unwrap_or(0);
    let page_items = shelves.into_iter().skip(offset).take(limit).collect();
    Ok(page_data_from_total(page_items, total, query))
}

/// Clone one public-market featured shelf into the caller's organization.
pub async fn import_public_featured_shelf<
    R: sdkwork_intelligence_plugins_service::PluginsRepository,
>(
    service: &PluginsService<R>,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    scope: &str,
    shelf_code: &str,
) -> ApiResult<SdkWorkResourceData<FeaturedShelfRecord>> {
    let shelf = service
        .import_public_featured_shelf(tenant_id, organization_id, operator_id, scope, shelf_code)
        .await?;
    Ok(item_data(shelf))
}
