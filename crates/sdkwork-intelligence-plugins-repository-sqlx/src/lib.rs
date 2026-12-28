mod catalog_snapshot;
mod entity_ids;
mod installations;
mod json_util;
mod postgres;

use sdkwork_featured_contract::{FeaturedShelfItemRecord, FeaturedShelfRecord};
use std::sync::Arc;

use async_trait::async_trait;
use sdkwork_id_core::SnowflakeIdGenerator;
use sdkwork_intelligence_plugins_service::{
    FeaturedShelfAccessRecord, PluginCatalogSort, PluginsRepository, PluginsResult,
};
use sdkwork_plugins_contract::{
    PluginCategoryRecord, PluginInstallationRecord, PluginLifecycleStatus, PluginRecord,
    PluginSummary, PublicMarketPublicationRecord, VisibilityPolicyRecord,
};
use sdkwork_utils_rust::data_visibility::VisibilityFilter;
use sdkwork_utils_rust::CatalogViewFilter;
use sdkwork_web_bootstrap::CatalogCache;
use sqlx::PgPool;

pub use catalog_snapshot::{PluginCatalogLoader, PluginCatalogSnapshot};

/// PostgreSQL-backed plugins repository over the `ai_plugin_category` and
/// `ai_plugin` tables. Snowflake ids are minted by the caller-provided
/// generator (owned by the database host, matching the MCP composition).
#[derive(Clone)]
pub struct SqlxPluginsRepository {
    pool: PgPool,
    id_generator: Arc<SnowflakeIdGenerator>,
    /// Process catalog snapshot. `None` keeps every page on the statement,
    /// which is the right shape for a caller that never wires a refresher.
    catalog_cache: Option<Arc<CatalogCache<PluginCatalogSnapshot>>>,
}

impl SqlxPluginsRepository {
    pub fn new(pool: PgPool, id_generator: Arc<SnowflakeIdGenerator>) -> Self {
        Self {
            pool,
            id_generator,
            catalog_cache: None,
        }
    }

    /// Attach the process catalog snapshot so an unfiltered marketplace page is
    /// answered from memory instead of the page statement.
    pub fn with_catalog_cache(mut self, cache: Arc<CatalogCache<PluginCatalogSnapshot>>) -> Self {
        self.catalog_cache = Some(cache);
        self
    }

    /// Best-effort invalidation after a committed catalog write.
    ///
    /// The flag only asks the refresher to rebuild soon; the refresh task owns
    /// every failure, so a write never fails because of it.
    fn invalidate_catalog(&self) {
        if let Some(cache) = &self.catalog_cache {
            cache.mark_dirty();
        }
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub fn id_generator(&self) -> Arc<SnowflakeIdGenerator> {
        self.id_generator.clone()
    }
}

#[async_trait]
impl PluginsRepository for SqlxPluginsRepository {
    async fn list_categories(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<Vec<PluginCategoryRecord>> {
        postgres::list_categories(&self.pool, tenant_id, organization_id).await
    }

    async fn list_categories_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<PluginLifecycleStatus>,
        limit: i64,
        offset: i64,
    ) -> PluginsResult<(Vec<PluginCategoryRecord>, i64)> {
        postgres::list_categories_page(
            &self.pool,
            tenant_id,
            organization_id,
            filter,
            keyword,
            lifecycle_status,
            limit,
            offset,
        )
        .await
    }

    async fn get_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_code: &str,
    ) -> PluginsResult<PluginCategoryRecord> {
        postgres::get_category(&self.pool, tenant_id, organization_id, category_code).await
    }

    async fn upsert_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        command: &sdkwork_intelligence_plugins_service::UpsertFeaturedShelfCommand,
    ) -> PluginsResult<FeaturedShelfRecord> {
        postgres::upsert_featured_shelf(
            &self.pool,
            self.id_generator.as_ref(),
            tenant_id,
            organization_id,
            operator_id,
            command,
        )
        .await
    }

    async fn delete_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> PluginsResult<()> {
        postgres::delete_featured_shelf(&self.pool, tenant_id, organization_id, scope, shelf_code)
            .await
    }

    async fn list_featured_shelves(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> PluginsResult<Vec<FeaturedShelfRecord>> {
        postgres::list_featured_shelves(&self.pool, tenant_id, organization_id, scope).await
    }

    async fn list_featured_shelves_with_access(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> PluginsResult<Vec<FeaturedShelfAccessRecord>> {
        postgres::list_featured_shelves_with_access(&self.pool, tenant_id, organization_id, scope)
            .await
    }

    async fn list_catalog_categories(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<Vec<PluginCategoryRecord>> {
        postgres::list_catalog_categories(&self.pool, tenant_id, organization_id).await
    }

    async fn list_catalog_categories_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> PluginsResult<(Vec<PluginCategoryRecord>, i64)> {
        postgres::list_catalog_categories_page(
            &self.pool,
            tenant_id,
            organization_id,
            filter,
            keyword,
            limit,
            offset,
        )
        .await
    }

    async fn create_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        record: PluginCategoryRecord,
    ) -> PluginsResult<Option<PluginCategoryRecord>> {
        let stored = postgres::create_category(
            &self.pool,
            &self.id_generator,
            tenant_id,
            organization_id,
            operator_id,
            record,
        )
        .await?;
        // A category's lifecycle gates its plugins in the catalog predicate
        // and the snapshot fill, so every category write refreshes both.
        self.invalidate_catalog();
        Ok(stored)
    }

    async fn update_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        category_code: &str,
        record: PluginCategoryRecord,
    ) -> PluginsResult<PluginCategoryRecord> {
        let stored = postgres::update_category(
            &self.pool,
            tenant_id,
            organization_id,
            operator_id,
            category_code,
            record,
        )
        .await?;
        self.invalidate_catalog();
        Ok(stored)
    }

    async fn delete_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        category_code: &str,
    ) -> PluginsResult<PluginCategoryRecord> {
        let deleted = postgres::delete_category(
            &self.pool,
            tenant_id,
            organization_id,
            operator_id,
            category_code,
        )
        .await?;
        self.invalidate_catalog();
        Ok(deleted)
    }

    async fn set_categories_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        source_status: PluginLifecycleStatus,
        target_status: PluginLifecycleStatus,
    ) -> PluginsResult<u64> {
        let moved = postgres::set_categories_status(
            &self.pool,
            tenant_id,
            organization_id,
            operator_id,
            source_status,
            target_status,
        )
        .await?;
        self.invalidate_catalog();
        Ok(moved)
    }

    async fn count_plugins_in_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_code: &str,
    ) -> PluginsResult<i64> {
        postgres::count_plugins_in_category(&self.pool, tenant_id, organization_id, category_code)
            .await
    }

    async fn apply_category_order(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        orders: &[(i64, i32)],
    ) -> PluginsResult<()> {
        postgres::apply_category_order(&self.pool, tenant_id, organization_id, operator_id, orders)
            .await
    }

    async fn list_plugins(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<Vec<PluginRecord>> {
        postgres::list_plugins(&self.pool, tenant_id, organization_id).await
    }

    async fn list_plugins_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<PluginLifecycleStatus>,
        limit: i64,
        offset: i64,
    ) -> PluginsResult<(Vec<PluginRecord>, i64)> {
        postgres::list_plugins_page(
            &self.pool,
            tenant_id,
            organization_id,
            filter,
            keyword,
            lifecycle_status,
            limit,
            offset,
        )
        .await
    }

    async fn list_public_plugins_page(
        &self,
        tenant_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> PluginsResult<(Vec<PluginRecord>, i64)> {
        postgres::list_public_plugins_page(&self.pool, tenant_id, filter, keyword, limit, offset)
            .await
    }

    async fn get_public_plugin(
        &self,
        tenant_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PluginRecord> {
        postgres::get_public_plugin(&self.pool, tenant_id, plugin_key).await
    }

    async fn import_public_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PluginRecord> {
        let record = postgres::import_public_plugin(
            &self.pool,
            self.id_generator.as_ref(),
            tenant_id,
            organization_id,
            operator_id,
            plugin_key,
        )
        .await?;
        self.invalidate_catalog();
        Ok(record)
    }

    async fn publish_public_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PublicMarketPublicationRecord> {
        let record = postgres::publish_public_plugin(
            &self.pool,
            self.id_generator.as_ref(),
            tenant_id,
            organization_id,
            operator_id,
            plugin_key,
        )
        .await?;
        self.invalidate_catalog();
        Ok(record)
    }

    async fn unpublish_public_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<()> {
        postgres::unpublish_public_plugin(
            &self.pool,
            tenant_id,
            organization_id,
            plugin_key,
        )
        .await?;
        self.invalidate_catalog();
        Ok(())
    }

    async fn list_public_plugin_publications(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<Vec<PublicMarketPublicationRecord>> {
        postgres::list_public_plugin_publications(&self.pool, tenant_id, organization_id).await
    }

    async fn summarize_plugins(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<PluginLifecycleStatus>,
    ) -> PluginsResult<PluginSummary> {
        postgres::summarize_plugins(
            &self.pool,
            tenant_id,
            organization_id,
            filter,
            keyword,
            lifecycle_status,
        )
        .await
    }

    async fn list_catalog_plugins(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        visibility: &VisibilityFilter,
    ) -> PluginsResult<Vec<PluginRecord>> {
        postgres::list_catalog_plugins(&self.pool, tenant_id, organization_id, user_id, visibility)
            .await
    }

    async fn list_catalog_plugins_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        filter: &CatalogViewFilter,
        featured_only: bool,
        sort: PluginCatalogSort,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
        visibility: &VisibilityFilter,
    ) -> PluginsResult<(Vec<PluginRecord>, i64)> {
        postgres::list_catalog_plugins_page(
            &self.pool,
            self.catalog_cache.as_deref(),
            tenant_id,
            organization_id,
            user_id,
            filter,
            featured_only,
            sort,
            keyword,
            limit,
            offset,
            visibility,
        )
        .await
    }

    async fn get_catalog_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        plugin_key: &str,
        visibility: &VisibilityFilter,
    ) -> PluginsResult<Option<PluginRecord>> {
        postgres::get_catalog_plugin(
            &self.pool,
            tenant_id,
            organization_id,
            user_id,
            plugin_key,
            visibility,
        )
        .await
    }

    async fn get_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<VisibilityPolicyRecord> {
        postgres::get_visibility_policy(&self.pool, tenant_id, organization_id).await
    }

    async fn update_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
        role_restriction_enabled: bool,
        expected_version: u64,
        updated_by: u64,
    ) -> PluginsResult<VisibilityPolicyRecord> {
        let record = postgres::update_visibility_policy(
            &self.pool,
            tenant_id,
            organization_id,
            role_restriction_enabled,
            expected_version,
            updated_by,
        )
        .await?;
        // The role policy changes which rows a marketplace page returns.
        self.invalidate_catalog();
        Ok(record)
    }

    async fn get_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PluginRecord> {
        postgres::get_plugin(&self.pool, tenant_id, organization_id, plugin_key).await
    }

    async fn create_plugin(
        &self,
        tenant_id: u64,
        operator_id: u64,
        record: PluginRecord,
    ) -> PluginsResult<PluginRecord> {
        let record = postgres::create_plugin(
            &self.pool,
            &self.id_generator,
            tenant_id,
            operator_id,
            record,
        )
        .await?;
        self.invalidate_catalog();
        Ok(record)
    }

    async fn update_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        plugin_key: &str,
        record: PluginRecord,
    ) -> PluginsResult<PluginRecord> {
        let record = postgres::update_plugin(
            &self.pool,
            tenant_id,
            organization_id,
            operator_id,
            plugin_key,
            record,
        )
        .await?;
        self.invalidate_catalog();
        Ok(record)
    }

    async fn delete_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PluginRecord> {
        let record =
            postgres::delete_plugin(&self.pool, tenant_id, organization_id, plugin_key).await?;
        self.invalidate_catalog();
        Ok(record)
    }

    async fn set_plugins_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        source_status: PluginLifecycleStatus,
        target_status: PluginLifecycleStatus,
        category_code: Option<&str>,
    ) -> PluginsResult<u64> {
        let moved = postgres::set_plugins_status(
            &self.pool,
            tenant_id,
            organization_id,
            operator_id,
            source_status,
            target_status,
            category_code,
        )
        .await?;
        self.invalidate_catalog();
        Ok(moved)
    }

    async fn sync_installation(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        record: PluginInstallationRecord,
    ) -> PluginsResult<PluginInstallationRecord> {
        installations::sync_installation(
            &self.pool,
            &self.id_generator,
            tenant_id,
            organization_id,
            user_id,
            record,
        )
        .await
    }

    async fn get_installation(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        host_id: &str,
        plugin_key: &str,
    ) -> PluginsResult<Option<PluginInstallationRecord>> {
        installations::get_installation(
            &self.pool,
            tenant_id,
            organization_id,
            user_id,
            host_id,
            plugin_key,
        )
        .await
    }
}
