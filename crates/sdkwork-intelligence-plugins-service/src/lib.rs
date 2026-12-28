//! Plugins domain service: command validation, record assembly, and the
//! repository contract shared by the in-memory and SQLx implementations.

mod commands;
mod in_memory;
mod validation;

#[cfg(test)]
mod catalog_scope_tests;
#[cfg(test)]
mod category_tests;
#[cfg(test)]
mod featured_shelf_tests;
#[cfg(test)]
mod installation_tests;
#[cfg(test)]
mod public_market_tests;
#[cfg(test)]
mod summary_tests;
#[cfg(test)]
mod validation_tests;

use async_trait::async_trait;
use sdkwork_featured_contract::FeaturedShelfRecord;
use thiserror::Error;

pub use commands::{
    CreatePluginCategoryCommand, CreatePluginCommand, FeaturedShelfMemberCommand,
    MovePluginCategoryCommand, PluginCategoryMoveDirection, UpdatePluginCategoryCommand,
    UpdatePluginCommand, UpsertFeaturedShelfCommand,
};
pub use in_memory::InMemoryPluginRepository;
use sdkwork_plugins_contract::{
    category_template_catalog, data_template_catalog, find_category_template, find_data_template,
    CategoryTemplateApplyResult, CategoryTemplateCatalog, DataTemplateApplyResult,
    DataTemplateCatalog, PluginCategoryRecord, PluginImplementationType, PluginInstallationRecord,
    PluginInstallationSyncCommand, PluginLifecycleStatus, PluginRecord, PluginSummary,
    PluginVisibility, PublicMarketPublicationRecord, VisibilityPolicyRecord,
};
use sdkwork_utils_rust::data_visibility::{
    grants_restrict_visibility, VisibilityFilter, VisibilityPolicy, VisibilityViewer,
};
use std::collections::{BTreeMap, HashMap, HashSet};

/// A curated shelf together with the governance columns that decide whether a
/// consuming catalog audience may see the shelf itself.
///
/// The shared [`FeaturedShelfRecord`] projects curation only. The admin surface
/// keeps reading that shape through [`PluginsRepository::list_featured_shelves`];
/// the consuming App surface reads this projection so a shelf's own visibility
/// and granted roles narrow the same list as its members.
#[derive(Debug, Clone, PartialEq)]
pub struct FeaturedShelfAccessRecord {
    pub shelf: FeaturedShelfRecord,
    pub visibility: PluginVisibility,
    pub organization_id: u64,
    /// Creator of the shelf, used as the owner for `private` shelves; the
    /// curation table has no separate owner column.
    pub owner_user_id: u64,
    pub allowed_role_codes: Vec<String>,
}

impl FeaturedShelfAccessRecord {
    /// Whether the shelf's own audience lane admits the caller.
    ///
    /// Mirrors the plugin audience rule: `tenant`/`public` shelves stay open to
    /// every caller of the tenant, `organization` shelves only to their own
    /// organization scope, and `private` shelves only to their creator.
    pub fn audience_allows(&self, organization_id: u64, user_id: u64) -> bool {
        match self.visibility {
            PluginVisibility::Tenant | PluginVisibility::Public => true,
            PluginVisibility::Organization => self.organization_id == organization_id,
            PluginVisibility::Private => self.owner_user_id == user_id,
        }
    }

    /// Whether the shelf's own role grants admit the viewer.
    ///
    /// An empty grant list leaves the shelf open to every viewer; a populated
    /// list is checked only while the catalog's tenant policy is enabled.
    pub fn role_allows(&self, visibility: &VisibilityFilter) -> bool {
        visibility.allows_record(
            grants_restrict_visibility(&self.allowed_role_codes),
            &self.allowed_role_codes,
        )
    }
}

/// Disabled-policy viewer used by internal callers that do not carry a role
/// scope (tests and owner-only paths).
fn all_roles_filter() -> VisibilityFilter {
    VisibilityFilter::new(&VisibilityPolicy::all_roles(), VisibilityViewer::default())
}
use sdkwork_utils_rust::CatalogViewFilter;

#[derive(Debug, Error)]
pub enum PluginsServiceError {
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error("conflict: {0}")]
    Conflict(String),
    /// The operation is bound to one non-zero organization, so a `TENANT`
    /// login (sentinel organization 0) cannot perform it (`40304`).
    #[error("organization scope required: {0}")]
    OrganizationScopeRequired(String),
    #[error("repository error: {0}")]
    Repository(String),
}

pub type PluginsResult<T> = Result<T, PluginsServiceError>;

fn parse_category_template_locale(locale: Option<&str>) -> PluginsResult<bool> {
    match locale.map(str::trim).filter(|value| !value.is_empty()) {
        None | Some("zh-CN") => Ok(false),
        Some("en-US") => Ok(true),
        Some(other) => Err(PluginsServiceError::InvalidArgument(format!(
            "locale must be zh-CN or en-US: {other}"
        ))),
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PluginCatalogSort {
    #[default]
    UpdatedAtDesc,
    UsageCountDesc,
}

/// Persistence contract for plugin categories and plugins. Tenant and operator
/// identities are explicit parameters: the wire records stay projection-only.
#[async_trait]
pub trait PluginsRepository: Send + Sync {
    async fn list_categories(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<Vec<PluginCategoryRecord>>;

    /// Paged admin categories: `filter`, `keyword` and the optional lifecycle
    /// narrowing narrow in the store and the returned total is the filtered
    /// row count, not the page length. Soft-deleted rows never appear.
    async fn list_categories_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<PluginLifecycleStatus>,
        limit: i64,
        offset: i64,
    ) -> PluginsResult<(Vec<PluginCategoryRecord>, i64)>;

    /// Catalog-visible categories: only `active` rows, in registry order.
    ///
    /// The marketplace surface lists the taxonomy a visitor can actually file
    /// against; draft, disabled and archived categories stay admin-only. The
    /// caller's organization categories are combined with the verified
    /// tenant's tenant-global taxonomy through the declared base-data fallback,
    /// with an organization-owned code shadowing the same global code.
    async fn list_catalog_categories(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<Vec<PluginCategoryRecord>>;

    /// Paged catalog-visible categories; the total is the filtered, visible
    /// row count so `pageInfo.totalItems` never counts admin-only rows.
    async fn list_catalog_categories_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> PluginsResult<(Vec<PluginCategoryRecord>, i64)>;

    async fn get_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_code: &str,
    ) -> PluginsResult<PluginCategoryRecord>;

    /// Inserts a new category. `None` means a live row already owns the code;
    /// a soft-deleted row with the same code is revived instead of duplicated.
    async fn create_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        record: PluginCategoryRecord,
    ) -> PluginsResult<Option<PluginCategoryRecord>>;

    /// Overwrites every writeable field of one live category.
    async fn update_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        category_code: &str,
        record: PluginCategoryRecord,
    ) -> PluginsResult<PluginCategoryRecord>;

    /// Tenant-wide bulk category status flip in one statement, scoped to the
    /// caller's own tenant rows (platform rows at tenant `0` are shared
    /// registry rows and never move). Returns the number of rows moved.
    async fn set_categories_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        source_status: PluginLifecycleStatus,
        target_status: PluginLifecycleStatus,
    ) -> PluginsResult<u64>;

    /// Soft-deletes one live category and returns the tombstoned record.
    async fn delete_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        category_code: &str,
    ) -> PluginsResult<PluginCategoryRecord>;

    /// Number of live managed plugins filed under the category. The delete
    /// path uses it to refuse orphaning a taxonomy node that plugins still
    /// reference.
    async fn count_plugins_in_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_code: &str,
    ) -> PluginsResult<i64>;

    /// Rewrites one sibling group's order: `orders` is the complete
    /// `(category_id, sort_order)` set the caller already computed.
    async fn apply_category_order(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        orders: &[(i64, i32)],
    ) -> PluginsResult<()>;

    async fn list_plugins(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<Vec<PluginRecord>>;

    /// Paged admin plugins: the store applies the catalog view filter, the
    /// keyword and the optional lifecycle narrowing, orders the filtered set,
    /// and returns its total row count. Soft-deleted rows never appear.
    async fn list_plugins_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<PluginLifecycleStatus>,
        limit: i64,
        offset: i64,
    ) -> PluginsResult<(Vec<PluginRecord>, i64)>;

    /// Paged public-market plugins: only active, catalog-visible rows of the
    /// verified tenant's tenant-global tier (`organization_id = 0`), excluding
    /// `private` rows. Every returned plugin is hydrated with its child
    /// targets/media/capabilities.
    async fn list_public_plugins_page(
        &self,
        tenant_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> PluginsResult<(Vec<PluginRecord>, i64)>;

    /// One active public-market plugin by key from the tenant-global tier.
    async fn get_public_plugin(
        &self,
        tenant_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PluginRecord>;

    /// Clones one public-market plugin (and its child targets/media/capability
    /// rows plus role grants) into `organization_id` as a new plugin owned by
    /// `operator_id` with organization visibility, unfeatured.
    async fn import_public_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PluginRecord>;

    /// Publishes one active non-private plugin of `organization_id` to the
    /// verified tenant's tenant-global public market by cloning it together
    /// with its child targets/media/capabilities and role grants, and records
    /// the derived public clone id on the source row.
    async fn publish_public_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PublicMarketPublicationRecord>;

    /// Unpublishes one plugin of `organization_id`: hard-deletes only its
    /// derived tenant-global public clone and children, then clears the source
    /// row's publication link.
    async fn unpublish_public_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<()>;

    /// Lists active public-market publications of `organization_id`'s own
    /// non-deleted source plugins.
    async fn list_public_plugin_publications(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<Vec<PublicMarketPublicationRecord>>;

    /// Tenant-and-organization-scoped aggregate over every non-deleted plugin
    /// matching the same filters as `list_plugins_page`, independent of any
    /// page window. The store applies the tenant/organization scope, keyword,
    /// catalog view and optional lifecycle narrowing before counting.
    async fn summarize_plugins(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<PluginLifecycleStatus>,
    ) -> PluginsResult<PluginSummary>;

    /// Catalog-visible plugins: only `active` rows inside the caller's
    /// visibility scope.
    ///
    /// The marketplace lists what a visitor can install; draft, disabled and
    /// archived plugins stay admin-only. The caller's organization rows are
    /// combined with the verified tenant's tenant-global rows through the
    /// declared base-data fallback; `organization` rows bind the caller's
    /// organization, `private` rows bind both that organization and the user,
    /// and an active organization row shadows the same tenant-global key.
    async fn list_catalog_plugins(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        visibility: &VisibilityFilter,
    ) -> PluginsResult<Vec<PluginRecord>>;

    /// Paged catalog-visible plugins; the total is the filtered, visible row
    /// count so `pageInfo.totalItems` never counts admin-only or out-of-scope
    /// rows. `featured_only` narrows the same filtered set before pagination.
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
    ) -> PluginsResult<(Vec<PluginRecord>, i64)>;

    /// Catalog plugin by key: `None` when no `active` row is inside the
    /// caller's visibility scope, so the marketplace answers 404 for a plugin
    /// it would not list.
    async fn get_catalog_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        plugin_key: &str,
        visibility: &VisibilityFilter,
    ) -> PluginsResult<Option<PluginRecord>>;

    async fn get_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<VisibilityPolicyRecord>;
    async fn update_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
        role_restriction_enabled: bool,
        expected_version: u64,
        updated_by: u64,
    ) -> PluginsResult<VisibilityPolicyRecord>;

    async fn get_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PluginRecord>;

    async fn create_plugin(
        &self,
        tenant_id: u64,
        operator_id: u64,
        record: PluginRecord,
    ) -> PluginsResult<PluginRecord>;

    async fn update_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        plugin_key: &str,
        record: PluginRecord,
    ) -> PluginsResult<PluginRecord>;

    async fn delete_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PluginRecord>;

    /// Tenant-wide bulk plugin status flip in one statement: every live
    /// plugin of the tenant at `source_status` moves to `target_status`,
    /// optionally narrowed to one category code. Returns the number of rows
    /// moved; rows already at the target are untouched.
    async fn set_plugins_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        source_status: PluginLifecycleStatus,
        target_status: PluginLifecycleStatus,
        category_code: Option<&str>,
    ) -> PluginsResult<u64>;

    /// Persist one confirmed Host mutation together with its catalog snapshot.
    async fn sync_installation(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        record: PluginInstallationRecord,
    ) -> PluginsResult<PluginInstallationRecord>;

    /// Place or replace one shelf together with its whole member set.
    ///
    /// Replacing the set keeps curation editing idempotent: the request carries
    /// the members the shelf should end up with, and a member dropped from the
    /// list is dropped from the shelf.
    async fn upsert_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        command: &UpsertFeaturedShelfCommand,
    ) -> PluginsResult<FeaturedShelfRecord>;

    /// Remove one shelf and its members. A missing shelf is not an error.
    async fn delete_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> PluginsResult<()>;

    /// Curated shelves of one scope, in curation order, each with its members.
    ///
    /// Curation is its own model: a shelf is a single placement or a collection,
    /// and its members are item keys the owning catalog resolves. A store that
    /// has no curation rows yet answers an empty list.
    async fn list_featured_shelves(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> PluginsResult<Vec<FeaturedShelfRecord>>;

    /// Curated shelves of one scope plus their own audience and role-grant
    /// columns. The App surface filters with this projection and reads the
    /// caller's organization shelves together with the verified tenant's
    /// tenant-global public/tenant shelves through the declared base-data
    /// fallback (an organization shelf code shadows the global shelf); the
    /// admin surface keeps [`Self::list_featured_shelves`] bound to the
    /// resolved organization exactly.
    async fn list_featured_shelves_with_access(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> PluginsResult<Vec<FeaturedShelfAccessRecord>>;

    /// Existing installation used to remove a plugin without exposing a hidden
    /// or newly private catalog record.
    async fn get_installation(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        host_id: &str,
        plugin_key: &str,
    ) -> PluginsResult<Option<PluginInstallationRecord>>;
}

pub struct PluginsService<R: PluginsRepository> {
    repository: R,
}

impl<R: PluginsRepository> PluginsService<R> {
    pub fn new(repository: R) -> Self {
        Self { repository }
    }

    /// Place or replace one shelf.
    ///
    /// The command is validated here because the shape is the contract: a kind
    /// that disagrees with its member count, a duplicate member, or an unknown
    /// scope is a caller mistake, not a stored shelf.
    pub async fn upsert_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        command: &UpsertFeaturedShelfCommand,
    ) -> PluginsResult<FeaturedShelfRecord> {
        validation::validate_featured_shelf_command(command)?;
        self.repository
            .upsert_featured_shelf(tenant_id, organization_id, operator_id, command)
            .await
    }

    /// Remove one shelf and its members.
    pub async fn delete_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> PluginsResult<()> {
        if !validation::FEATURED_SCOPES.contains(&scope) {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "unsupported featured scope: {scope}"
            )));
        }
        self.repository
            .delete_featured_shelf(tenant_id, organization_id, scope, shelf_code)
            .await
    }

    /// Curated shelves of one scope.
    ///
    /// The scope is validated here because it selects a catalog: an unknown
    /// scope is a caller mistake, not an empty shelf.
    pub async fn list_featured_shelves(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> PluginsResult<Vec<FeaturedShelfRecord>> {
        const SCOPES: [&str; 4] = ["plugin", "skill", "mcp", "expert"];
        if !SCOPES.contains(&scope) {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "unsupported featured scope: {scope}"
            )));
        }
        self.repository
            .list_featured_shelves(tenant_id, organization_id, scope)
            .await
    }

    /// Curated shelves together with the governance columns the consuming
    /// surface must evaluate before showing a shelf or any of its members.
    pub async fn list_featured_shelves_with_access(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> PluginsResult<Vec<FeaturedShelfAccessRecord>> {
        const SCOPES: [&str; 4] = ["plugin", "skill", "mcp", "expert"];
        if !SCOPES.contains(&scope) {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "unsupported featured scope: {scope}"
            )));
        }
        self.repository
            .list_featured_shelves_with_access(tenant_id, organization_id, scope)
            .await
    }

    pub async fn list_categories(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<Vec<PluginCategoryRecord>> {
        self.repository
            .list_categories(tenant_id, organization_id)
            .await
    }

    /// Catalog-visible categories for the marketplace surface.
    pub async fn list_catalog_categories(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<Vec<PluginCategoryRecord>> {
        self.repository
            .list_catalog_categories(tenant_id, organization_id)
            .await
    }

    /// One admin category page with store-side filtering and the filtered total.
    pub async fn list_categories_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<PluginLifecycleStatus>,
        limit: i64,
        offset: i64,
    ) -> PluginsResult<(Vec<PluginCategoryRecord>, i64)> {
        self.repository
            .list_categories_page(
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

    /// One marketplace category page; admin-only rows never reach the total.
    pub async fn list_catalog_categories_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> PluginsResult<(Vec<PluginCategoryRecord>, i64)> {
        self.repository
            .list_catalog_categories_page(
                tenant_id,
                organization_id,
                filter,
                keyword,
                limit,
                offset,
            )
            .await
    }

    pub async fn get_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_code: &str,
    ) -> PluginsResult<PluginCategoryRecord> {
        validation::validate_category_code(category_code)?;
        self.repository
            .get_category(tenant_id, organization_id, category_code)
            .await
    }

    /// Creates one category.
    ///
    /// A code that a live row already owns is rejected instead of silently
    /// overwriting it (create semantics, not upsert). An omitted `sortOrder`
    /// appends the category after the last sibling so a new taxonomy node does
    /// not jump ahead of curated ordering, and the placement is checked against
    /// the whole tree before the store writes it.
    pub async fn create_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        command: CreatePluginCategoryCommand,
    ) -> PluginsResult<PluginCategoryRecord> {
        let mut record = validation::category_record_from_create(
            tenant_id,
            organization_id,
            operator_id,
            &command,
        )?;
        if self
            .repository
            .get_category(tenant_id, organization_id, &record.category_code)
            .await
            .is_ok()
        {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "category_code already exists: {}",
                record.category_code
            )));
        }
        let categories = self
            .repository
            .list_categories(tenant_id, organization_id)
            .await?;
        validation::validate_category_placement(
            &categories,
            record.category_code.as_str(),
            0,
            record.parent_id,
        )?;
        if command.sort_order.is_none() {
            record.sort_order = next_sibling_sort_order(&categories, record.parent_id);
        }
        self.repository
            .create_category(tenant_id, organization_id, operator_id, record)
            .await?
            .ok_or_else(|| {
                PluginsServiceError::InvalidArgument(format!(
                    "category_code already exists: {}",
                    command.category_code
                ))
            })
    }

    /// Applies one partial update to a live category.
    pub async fn update_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        category_code: &str,
        command: UpdatePluginCategoryCommand,
    ) -> PluginsResult<PluginCategoryRecord> {
        validation::validate_category_code(category_code)?;
        let mut record = self
            .repository
            .get_category(tenant_id, organization_id, category_code)
            .await?;
        let categories = self
            .repository
            .list_categories(tenant_id, organization_id)
            .await?;
        validation::apply_category_update(&mut record, &command)?;
        validation::validate_category_placement(
            &categories,
            record.category_code.as_str(),
            record.id,
            record.parent_id,
        )?;
        self.repository
            .update_category(
                tenant_id,
                organization_id,
                operator_id,
                category_code,
                record,
            )
            .await
    }

    /// Soft-deletes one category.
    ///
    /// A category that still owns a subtree or that live plugins reference is
    /// refused: deleting it would orphan those rows and hide them from the
    /// admin filter that resolves the code.
    pub async fn delete_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        category_code: &str,
    ) -> PluginsResult<PluginCategoryRecord> {
        validation::validate_category_code(category_code)?;
        let category = self
            .repository
            .get_category(tenant_id, organization_id, category_code)
            .await?;
        let categories = self
            .repository
            .list_categories(tenant_id, organization_id)
            .await?;
        let descendant_ids = validation::descendant_category_ids(&categories, category.id);
        let descendant_codes = categories
            .iter()
            .filter(|candidate| descendant_ids.contains(&candidate.id))
            .map(|candidate| candidate.category_code.as_str())
            .collect::<std::collections::HashSet<_>>();
        let mut referenced = 0_i64;
        for code in std::iter::once(category_code.to_string())
            .chain(descendant_codes.iter().map(|code| (*code).to_string()))
        {
            referenced += self
                .repository
                .count_plugins_in_category(tenant_id, organization_id, code.as_str())
                .await?;
        }
        if referenced > 0 || !descendant_ids.is_empty() {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "category {category_code} is still referenced by {referenced} plugin(s) and {} descendant categor(ies)",
                descendant_ids.len()
            )));
        }
        self.repository
            .delete_category(tenant_id, organization_id, operator_id, category_code)
            .await
    }

    /// Tenant-wide bulk category enable/disable, scoped to the caller's own
    /// tenant rows. Only the `active`/`disabled` pair is accepted.
    pub async fn set_categories_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        target_status: PluginLifecycleStatus,
    ) -> PluginsResult<u64> {
        let source_status = target_status.bulk_source_status().ok_or_else(|| {
            PluginsServiceError::InvalidArgument(
                "target lifecycleStatus must be active or disabled".to_string(),
            )
        })?;
        self.repository
            .set_categories_status(
                tenant_id,
                organization_id,
                operator_id,
                source_status,
                target_status,
            )
            .await
    }

    /// Moves one category one position up or down among its siblings.
    ///
    /// Only the sibling group is renumbered, so moving a child never disturbs
    /// another parent's children.
    pub async fn move_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        category_code: &str,
        command: MovePluginCategoryCommand,
    ) -> PluginsResult<()> {
        validation::validate_category_code(category_code)?;
        let categories = self
            .repository
            .list_categories(tenant_id, organization_id)
            .await?;
        let category = categories
            .iter()
            .find(|record| {
                record.category_code == category_code && record.organization_id == organization_id
            })
            .cloned()
            .ok_or_else(|| PluginsServiceError::NotFound(category_code.to_string()))?;
        let mut siblings = categories
            .iter()
            .filter(|candidate| {
                candidate.parent_id == category.parent_id
                    && candidate.organization_id == organization_id
            })
            .cloned()
            .collect::<Vec<_>>();
        siblings.sort_by(|left, right| {
            left.sort_order
                .cmp(&right.sort_order)
                .then_with(|| right.created_at.cmp(&left.created_at))
                .then_with(|| right.id.cmp(&left.id))
        });
        let index = siblings
            .iter()
            .position(|candidate| candidate.id == category.id)
            .ok_or_else(|| PluginsServiceError::NotFound(category_code.to_string()))?;
        let target = match command.direction {
            PluginCategoryMoveDirection::Up => index.checked_sub(1).ok_or_else(|| {
                PluginsServiceError::InvalidArgument(format!(
                    "category {category_code} is already first among its siblings"
                ))
            })?,
            PluginCategoryMoveDirection::Down => {
                if index + 1 >= siblings.len() {
                    return Err(PluginsServiceError::InvalidArgument(format!(
                        "category {category_code} is already last among its siblings"
                    )));
                }
                index + 1
            }
        };
        siblings.swap(index, target);
        let orders = siblings
            .iter()
            .enumerate()
            .map(|(position, sibling)| {
                (
                    sibling.id,
                    i32::try_from(position)
                        .unwrap_or(i32::MAX)
                        .saturating_mul(10),
                )
            })
            .collect::<Vec<_>>();
        self.repository
            .apply_category_order(tenant_id, organization_id, operator_id, &orders)
            .await
    }

    pub async fn list_plugins(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<Vec<PluginRecord>> {
        self.repository
            .list_plugins(tenant_id, organization_id)
            .await
    }

    /// One admin plugin page with store-side filtering and the filtered total.
    pub async fn list_plugins_page(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<PluginLifecycleStatus>,
        limit: i64,
        offset: i64,
    ) -> PluginsResult<(Vec<PluginRecord>, i64)> {
        self.repository
            .list_plugins_page(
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

    /// Public-market plugin page for the admin import picker: active
    /// tenant-global rows (`organization_id = 0`) of the verified tenant.
    pub async fn list_public_plugins_page(
        &self,
        tenant_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> PluginsResult<(Vec<PluginRecord>, i64)> {
        self.repository
            .list_public_plugins_page(tenant_id, filter, keyword, limit, offset)
            .await
    }

    /// One active public-market plugin by key.
    pub async fn get_public_plugin(
        &self,
        tenant_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PluginRecord> {
        validation::validate_plugin_key(plugin_key)?;
        self.repository
            .get_public_plugin(tenant_id, plugin_key)
            .await
    }

    /// Imports one public-market plugin into the caller's organization.
    pub async fn import_public_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PluginRecord> {
        if organization_id == 0 {
            return Err(PluginsServiceError::OrganizationScopeRequired(
                "importing a public plugin requires an ORGANIZATION login".to_string(),
            ));
        }
        validation::validate_plugin_key(plugin_key)?;
        self.repository
            .import_public_plugin(tenant_id, organization_id, operator_id, plugin_key)
            .await
    }

    /// Publishes one organization-owned plugin to the tenant-global public
    /// market. Requires an ORGANIZATION login (`40304` for a tenant login).
    pub async fn publish_public_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PublicMarketPublicationRecord> {
        if organization_id == 0 {
            return Err(PluginsServiceError::OrganizationScopeRequired(
                "publishing a plugin to the public market requires an ORGANIZATION login"
                    .to_string(),
            ));
        }
        validation::validate_plugin_key(plugin_key)?;
        self.repository
            .publish_public_plugin(tenant_id, organization_id, operator_id, plugin_key)
            .await
    }

    /// Unpublishes one organization-owned plugin from the public market.
    /// Requires an ORGANIZATION login (`40304` for a tenant login).
    pub async fn unpublish_public_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<()> {
        if organization_id == 0 {
            return Err(PluginsServiceError::OrganizationScopeRequired(
                "unpublishing a plugin from the public market requires an ORGANIZATION login"
                    .to_string(),
            ));
        }
        validation::validate_plugin_key(plugin_key)?;
        self.repository
            .unpublish_public_plugin(tenant_id, organization_id, plugin_key)
            .await
    }

    /// Lists the caller organization's active public-market publications.
    /// Requires an ORGANIZATION login (`40304` for a tenant login).
    pub async fn list_public_plugin_publications(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<Vec<PublicMarketPublicationRecord>> {
        if organization_id == 0 {
            return Err(PluginsServiceError::OrganizationScopeRequired(
                "listing public market publications requires an ORGANIZATION login".to_string(),
            ));
        }
        self.repository
            .list_public_plugin_publications(tenant_id, organization_id)
            .await
    }

    /// Public-market plugin category page: the verified tenant's
    /// tenant-global (`organization_id = 0`) category rows.
    /// Backend-maintained industry category template catalog.
    pub fn list_category_templates(&self) -> CategoryTemplateCatalog {
        category_template_catalog()
    }

    /// Backend-maintained industry data template catalog for one-step plugin
    /// initialization under already configured categories.
    pub fn list_data_templates(&self) -> DataTemplateCatalog {
        data_template_catalog()
    }

    /// Initializes one industry data template in the caller's exact login
    /// scope. The matching industry category template must already be
    /// initialized; missing prerequisite category codes fail before any plugin
    /// is written. Existing plugin keys are reused untouched, making repeated
    /// applies idempotent.
    pub async fn apply_data_template(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        template_code: &str,
        locale: Option<&str>,
    ) -> PluginsResult<DataTemplateApplyResult> {
        let english = parse_category_template_locale(locale)?;
        let template_code = template_code.trim();
        let template = find_data_template(template_code).ok_or_else(|| {
            PluginsServiceError::NotFound(format!("plugin data template {template_code}"))
        })?;
        let categories: HashSet<String> = self
            .repository
            .list_categories(tenant_id, organization_id)
            .await?
            .into_iter()
            .filter(|record| record.organization_id == organization_id)
            .map(|record| record.category_code)
            .collect();
        let missing: Vec<&str> = template
            .required_category_codes
            .iter()
            .map(String::as_str)
            .filter(|code| !categories.contains(*code))
            .collect();
        if !missing.is_empty() {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "initialize the matching industry category template first; missing category codes: {}",
                missing.join(", ")
            )));
        }
        let mut created_count = 0_u32;
        let mut reused_count = 0_u32;
        for item in &template.items {
            match self
                .repository
                .get_plugin(tenant_id, organization_id, &item.item_code)
                .await
            {
                Ok(_) => {
                    reused_count = reused_count.saturating_add(1);
                    continue;
                }
                Err(PluginsServiceError::NotFound(_)) => {}
                Err(error) => return Err(error),
            }
            let name = if english {
                item.name_en.trim()
            } else {
                item.name.trim()
            };
            let description = if english {
                item.description_en.trim()
            } else {
                item.description.trim()
            };
            let command = CreatePluginCommand {
                plugin_key: item.item_code.clone(),
                name: name.to_string(),
                description: Some(description.to_string()),
                name_locales: serde_json::json!({
                    "zh-CN": item.name,
                    "en-US": item.name_en,
                }),
                description_locales: serde_json::json!({
                    "zh-CN": item.description,
                    "en-US": item.description_en,
                }),
                icon_url: None,
                featured: false,
                featured_order: 0,
                featured_title_locales: serde_json::json!({}),
                featured_description_locales: serde_json::json!({}),
                featured_image_url: None,
                category_id: None,
                category_code: Some(item.category_code.clone()),
                version_label: Some("1.0.0".to_string()),
                provider: Some("sdkwork".to_string()),
                implementation_type: PluginImplementationType::SdkworkNative,
                visibility: Some(PluginVisibility::Organization),
                manifest: Some(serde_json::json!({
                    "sdkwork": {
                        "dataTemplate": template.template_code,
                        "industryCode": template.industry_code,
                        "categoryCode": item.category_code,
                    }
                })),
                source: None,
                marketplace_metadata: None,
                tags: item.tags.clone(),
                allowed_role_codes: Vec::new(),
            };
            self.create_plugin(tenant_id, organization_id, operator_id, command)
                .await?;
            created_count = created_count.saturating_add(1);
        }
        Ok(DataTemplateApplyResult {
            template_code: template.template_code,
            template_version: template.version,
            industry_code: template.industry_code,
            created_count,
            reused_count,
            total_count: u32::try_from(template.items.len()).unwrap_or(u32::MAX),
        })
    }

    /// Initializes one industry category template in the caller's exact login
    /// scope. Existing category codes are reused untouched; missing tree nodes
    /// are created parent-first, making repeated application idempotent.
    pub async fn apply_category_template(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        template_code: &str,
        locale: Option<&str>,
    ) -> PluginsResult<CategoryTemplateApplyResult> {
        let english = parse_category_template_locale(locale)?;
        let template_code = template_code.trim();
        let template = find_category_template(template_code).ok_or_else(|| {
            PluginsServiceError::NotFound(format!("plugin category template {template_code}"))
        })?;
        let mut existing: HashMap<String, PluginCategoryRecord> = self
            .repository
            .list_categories(tenant_id, organization_id)
            .await?
            .into_iter()
            .filter(|record| {
                record.organization_id == organization_id && !record.category_code.is_empty()
            })
            .map(|record| (record.category_code.clone(), record))
            .collect();
        let mut items = Vec::with_capacity(template.nodes.len());
        let mut created_count = 0_u32;
        let mut reused_count = 0_u32;
        for node in &template.nodes {
            if let Some(found) = existing.get(&node.code) {
                reused_count = reused_count.saturating_add(1);
                items.push(found.clone());
                continue;
            }
            let parent_id = match node.parent_code.as_deref() {
                None => None,
                Some(parent_code) => Some(
                    existing
                        .get(parent_code)
                        .map(|record| record.id)
                        .ok_or_else(|| {
                            PluginsServiceError::InvalidArgument(format!(
                                "category template node {} references missing parent {parent_code}",
                                node.code
                            ))
                        })?,
                ),
            };
            let name = if english {
                node.name_en.trim()
            } else {
                node.name.trim()
            };
            let description = if english {
                node.description_en.as_deref().map(str::trim)
            } else {
                node.description.as_deref().map(str::trim)
            }
            .filter(|value| !value.is_empty())
            .map(str::to_string);
            let command = CreatePluginCategoryCommand {
                category_code: node.code.clone(),
                name: name.to_string(),
                description: description.clone(),
                name_locales: serde_json::json!({
                    "zh-CN": node.name,
                    "en-US": node.name_en,
                }),
                description_locales: description
                    .as_ref()
                    .map(|value| serde_json::json!({ "zh-CN": value, "en-US": value }))
                    .unwrap_or_else(|| serde_json::json!({})),
                sort_order: Some(node.sort_order),
                lifecycle_status: Some(PluginLifecycleStatus::Active),
                parent_id,
                icon_ref: node.icon_ref.clone(),
                tags: node.tags.clone(),
                attributes: BTreeMap::new(),
            };
            let stored = self
                .create_category(tenant_id, organization_id, operator_id, command)
                .await?;
            existing.insert(node.code.clone(), stored.clone());
            created_count = created_count.saturating_add(1);
            items.push(stored);
        }
        Ok(CategoryTemplateApplyResult {
            template_code: template.template_code,
            template_version: template.version,
            industry_code: template.industry_code,
            created_count,
            reused_count,
            total_count: u32::try_from(items.len()).unwrap_or(u32::MAX),
            items,
        })
    }

    pub async fn list_public_categories_page(
        &self,
        tenant_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<PluginLifecycleStatus>,
        limit: i64,
        offset: i64,
    ) -> PluginsResult<(Vec<PluginCategoryRecord>, i64)> {
        self.repository
            .list_categories_page(
                tenant_id,
                0,
                filter,
                keyword,
                lifecycle_status,
                limit,
                offset,
            )
            .await
    }

    /// Imports one public-market category into the caller's organization,
    /// cloning its public ancestor chain top-down and remapping `parent_id`.
    /// A code already owned by the organization conflicts instead of
    /// overwriting the organization row.
    pub async fn import_public_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        category_code: &str,
    ) -> PluginsResult<PluginCategoryRecord> {
        if organization_id == 0 {
            return Err(PluginsServiceError::OrganizationScopeRequired(
                "importing a public plugin category requires an ORGANIZATION login".to_string(),
            ));
        }
        validation::validate_category_code(category_code)?;
        let public_categories = self.repository.list_categories(tenant_id, 0).await?;
        let target = public_categories
            .iter()
            .find(|category| category.category_code == category_code)
            .cloned()
            .ok_or_else(|| PluginsServiceError::NotFound(category_code.to_string()))?;
        let mut chain: Vec<PluginCategoryRecord> = vec![target.clone()];
        let mut cursor = target;
        let mut guard = 0usize;
        while cursor.parent_id != 0 {
            guard += 1;
            if guard > 16 {
                return Err(PluginsServiceError::InvalidArgument(
                    "public category ancestor chain is cyclic or too deep".to_string(),
                ));
            }
            let parent = public_categories
                .iter()
                .find(|category| category.id == cursor.parent_id)
                .cloned()
                .ok_or_else(|| {
                    PluginsServiceError::InvalidArgument(
                        "public category parent is missing from the public market".to_string(),
                    )
                })?;
            chain.push(parent.clone());
            cursor = parent;
        }
        chain.reverse();
        let mut mapped_parent_id: i64 = 0;
        let mut created: Option<PluginCategoryRecord> = None;
        for source in chain {
            if self
                .repository
                .get_category(tenant_id, organization_id, &source.category_code)
                .await
                .is_ok()
            {
                return Err(PluginsServiceError::Conflict(format!(
                    "plugin category already exists in this organization: {}",
                    source.category_code
                )));
            }
            let mut clone = source;
            clone.id = 0;
            clone.uuid = String::new();
            clone.organization_id = organization_id;
            clone.parent_id = mapped_parent_id;
            clone.version = 0;
            clone.created_at = String::new();
            clone.updated_at = String::new();
            validation::validate_category_record(&clone)?;
            let stored = self
                .repository
                .create_category(tenant_id, organization_id, operator_id, clone)
                .await?
                .ok_or_else(|| {
                    PluginsServiceError::Conflict(format!(
                        "plugin category already exists in this organization: {}",
                        category_code
                    ))
                })?;
            mapped_parent_id = stored.id;
            created = Some(stored);
        }
        created.ok_or_else(|| PluginsServiceError::NotFound(category_code.to_string()))
    }

    /// Public-market featured shelves of one scope: the verified tenant's
    /// tenant-global (`organization_id = 0`) shelves.
    pub async fn list_public_featured_shelves(
        &self,
        tenant_id: u64,
        scope: &str,
    ) -> PluginsResult<Vec<FeaturedShelfRecord>> {
        if !validation::FEATURED_SCOPES.contains(&scope) {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "unsupported featured scope: {scope}"
            )));
        }
        Ok(self
            .repository
            .list_featured_shelves_with_access(tenant_id, 0, scope)
            .await?
            .into_iter()
            .map(|record| record.shelf)
            .collect())
    }

    /// Imports one public-market featured shelf into the caller's
    /// organization under the same shelf code. Members reuse existing
    /// organization plugins, auto-import missing active public-market member
    /// plugins, and drop unresolvable members; a shelf code already owned by
    /// the organization conflicts.
    pub async fn import_public_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> PluginsResult<FeaturedShelfRecord> {
        if organization_id == 0 {
            return Err(PluginsServiceError::OrganizationScopeRequired(
                "importing a public featured shelf requires an ORGANIZATION login".to_string(),
            ));
        }
        if !validation::FEATURED_SCOPES.contains(&scope) {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "unsupported featured scope: {scope}"
            )));
        }
        let shelf_code = shelf_code.trim();
        if shelf_code.is_empty() {
            return Err(PluginsServiceError::InvalidArgument(
                "shelfCode is required".to_string(),
            ));
        }
        let source = self
            .repository
            .list_featured_shelves_with_access(tenant_id, 0, scope)
            .await?
            .into_iter()
            .find(|record| record.shelf.shelf_code == shelf_code)
            .ok_or_else(|| PluginsServiceError::NotFound(shelf_code.to_string()))?;
        let existing = self
            .repository
            .list_featured_shelves(tenant_id, organization_id, scope)
            .await?;
        if existing.iter().any(|shelf| shelf.shelf_code == shelf_code) {
            return Err(PluginsServiceError::Conflict(format!(
                "featured shelf already exists in this organization: {shelf_code}"
            )));
        }
        let mut members: Vec<FeaturedShelfMemberCommand> = Vec::new();
        for member in &source.shelf.items {
            if self
                .repository
                .get_plugin(tenant_id, organization_id, &member.item_key)
                .await
                .is_err()
            {
                match self
                    .repository
                    .get_public_plugin(tenant_id, &member.item_key)
                    .await
                {
                    Ok(_) => match self
                        .import_public_plugin(
                            tenant_id,
                            organization_id,
                            operator_id,
                            &member.item_key,
                        )
                        .await
                    {
                        Ok(_) | Err(PluginsServiceError::Conflict(_)) => {}
                        Err(PluginsServiceError::NotFound(_)) => continue,
                        Err(error) => return Err(error),
                    },
                    Err(PluginsServiceError::NotFound(_)) => continue,
                    Err(error) => return Err(error),
                }
            }
            members.push(FeaturedShelfMemberCommand {
                item_key: member.item_key.clone(),
                sort_order: member.sort_order,
                install_with_collection: member.install_with_collection,
                display_name: member.display_name.clone(),
                display_description: member.display_description.clone(),
            });
        }
        if members.is_empty() || (source.shelf.kind == "item" && members.len() != 1) {
            return Err(PluginsServiceError::InvalidArgument(
                "public featured shelf has no importable members".to_string(),
            ));
        }
        let command = UpsertFeaturedShelfCommand {
            scope: scope.to_string(),
            shelf_code: shelf_code.to_string(),
            kind: source.shelf.kind.clone(),
            title: source.shelf.title.clone(),
            description: source.shelf.description.clone(),
            title_locales: source.shelf.title_locales.clone(),
            description_locales: source.shelf.description_locales.clone(),
            artwork_url: source.shelf.artwork_url.clone(),
            sort_order: source.shelf.sort_order,
            visibility: Some(source.visibility.as_str().to_string()),
            allowed_role_codes: source.allowed_role_codes.clone(),
            members,
        };
        self.upsert_featured_shelf(tenant_id, organization_id, operator_id, &command)
            .await
    }

    /// Tenant-wide admin counts over all matching rows, not just one page.
    pub async fn summarize_plugins(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<PluginLifecycleStatus>,
    ) -> PluginsResult<PluginSummary> {
        self.repository
            .summarize_plugins(
                tenant_id,
                organization_id,
                filter,
                keyword,
                lifecycle_status,
            )
            .await
    }

    /// Catalog-visible plugins for the marketplace surface.
    pub async fn list_catalog_plugins(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        visibility: &VisibilityFilter,
    ) -> PluginsResult<Vec<PluginRecord>> {
        self.repository
            .list_catalog_plugins(tenant_id, organization_id, user_id, visibility)
            .await
    }

    /// One marketplace plugin page; admin-only and out-of-scope rows never
    /// reach the total.
    pub async fn list_catalog_plugins_page(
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
        self.repository
            .list_catalog_plugins_page(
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

    /// One marketplace plugin by key, or `None` when the caller cannot see it.
    pub async fn get_catalog_plugin_for_viewer(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        plugin_key: &str,
        visibility: &VisibilityFilter,
    ) -> PluginsResult<Option<PluginRecord>> {
        validation::validate_plugin_key(plugin_key)?;
        self.repository
            .get_catalog_plugin(tenant_id, organization_id, user_id, plugin_key, visibility)
            .await
    }

    /// Catalog lookup without an explicit viewer scope: the policy is disabled,
    /// so only the lifecycle and audience gates apply.
    pub async fn get_catalog_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<Option<PluginRecord>> {
        self.get_catalog_plugin_for_viewer(
            tenant_id,
            organization_id,
            user_id,
            plugin_key,
            &all_roles_filter(),
        )
        .await
    }

    pub async fn get_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<VisibilityPolicyRecord> {
        self.repository
            .get_visibility_policy(tenant_id, organization_id)
            .await
    }

    pub async fn update_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
        role_restriction_enabled: bool,
        expected_version: u64,
        updated_by: u64,
    ) -> PluginsResult<VisibilityPolicyRecord> {
        self.repository
            .update_visibility_policy(
                tenant_id,
                organization_id,
                role_restriction_enabled,
                expected_version,
                updated_by,
            )
            .await
    }

    pub async fn get_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PluginRecord> {
        validation::validate_plugin_key(plugin_key)?;
        self.repository
            .get_plugin(tenant_id, organization_id, plugin_key)
            .await
    }

    pub async fn create_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        command: CreatePluginCommand,
    ) -> PluginsResult<PluginRecord> {
        let record = validation::plugin_record_from_create(
            tenant_id,
            organization_id,
            operator_id,
            &command,
        )?;
        if self
            .repository
            .get_plugin(tenant_id, organization_id, &record.plugin_key)
            .await
            .is_ok()
        {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "plugin_key already exists: {}",
                record.plugin_key
            )));
        }
        self.repository
            .create_plugin(tenant_id, operator_id, record)
            .await
    }

    pub async fn update_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        plugin_key: &str,
        command: UpdatePluginCommand,
    ) -> PluginsResult<PluginRecord> {
        validation::validate_plugin_key(plugin_key)?;
        validation::validate_update_command(&command)?;
        let mut record = self
            .repository
            .get_plugin(tenant_id, organization_id, plugin_key)
            .await?;
        validation::apply_update(&mut record, &command);
        self.repository
            .update_plugin(tenant_id, organization_id, operator_id, plugin_key, record)
            .await
    }

    pub async fn delete_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PluginRecord> {
        validation::validate_plugin_key(plugin_key)?;
        self.repository
            .delete_plugin(tenant_id, organization_id, plugin_key)
            .await
    }

    /// Tenant-wide bulk enable/disable: every live managed plugin at the
    /// source status paired with `target_status` moves in one store
    /// statement, optionally narrowed to one category. Only the
    /// `active`/`disabled` pair is accepted.
    pub async fn set_plugins_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        target_status: PluginLifecycleStatus,
        category_code: Option<&str>,
    ) -> PluginsResult<u64> {
        let source_status = target_status.bulk_source_status().ok_or_else(|| {
            PluginsServiceError::InvalidArgument(
                "target lifecycleStatus must be active or disabled".to_string(),
            )
        })?;
        self.repository
            .set_plugins_status(
                tenant_id,
                organization_id,
                operator_id,
                source_status,
                target_status,
                category_code,
            )
            .await
    }

    /// Store a mutation only after the Host confirmed it. Installation and
    /// update require a currently visible catalog row, so a plugin an
    /// administrator has disabled stops accepting synced updates; removal
    /// reuses the previously stored snapshot so a retired catalog entry
    /// remains removable.
    pub async fn sync_installation_for_viewer(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        host_id: &str,
        command: PluginInstallationSyncCommand,
        visibility: &VisibilityFilter,
    ) -> PluginsResult<PluginInstallationRecord> {
        validation::validate_plugin_key(&command.plugin_key)?;
        let host_id = host_id.trim();
        if host_id.is_empty() || host_id.len() > 128 {
            return Err(PluginsServiceError::InvalidArgument(
                "hostId must contain 1 to 128 characters".to_string(),
            ));
        }
        if user_id == 0 {
            return Err(PluginsServiceError::InvalidArgument(
                "a verified user is required to synchronize an installation".to_string(),
            ));
        }
        let removed = command.action == sdkwork_plugins_contract::PluginInstallationAction::Removed;
        let existing = self
            .repository
            .get_installation(
                tenant_id,
                organization_id,
                user_id,
                host_id,
                &command.plugin_key,
            )
            .await?;
        let stored_snapshot = existing.as_ref().map(|record| record.snapshot.clone());
        let snapshot = match stored_snapshot {
            Some(snapshot) if removed => snapshot,
            _ => self
                .repository
                .get_catalog_plugin(
                    tenant_id,
                    organization_id,
                    user_id,
                    &command.plugin_key,
                    visibility,
                )
                .await?
                .ok_or_else(|| PluginsServiceError::NotFound(command.plugin_key.clone()))?,
        };
        let status = if removed {
            sdkwork_plugins_contract::PluginInstallationStatus::Removed
        } else {
            sdkwork_plugins_contract::PluginInstallationStatus::Installed
        };
        let record = PluginInstallationRecord {
            id: existing.as_ref().map_or(0, |record| record.id),
            host_id: host_id.to_string(),
            plugin_key: command.plugin_key,
            package_name: command
                .package_name
                .or_else(|| {
                    existing
                        .as_ref()
                        .and_then(|record| record.package_name.clone())
                })
                .or_else(|| snapshot.npm_package.clone()),
            version: command
                .version
                .or_else(|| existing.as_ref().and_then(|record| record.version.clone()))
                .or_else(|| snapshot.registry_version.clone())
                .or_else(|| {
                    let label = snapshot.version_label.trim();
                    (!label.is_empty()).then(|| label.to_string())
                }),
            install_spec: command
                .install_spec
                .or_else(|| {
                    existing
                        .as_ref()
                        .and_then(|record| record.install_spec.clone())
                })
                .or_else(|| {
                    snapshot
                        .install_target
                        .as_ref()
                        .map(|target| target.spec.clone())
                }),
            status,
            catalog_revision: snapshot.catalog_revision.clone(),
            snapshot,
            synchronized_at: String::new(),
            removed_at: existing
                .as_ref()
                .and_then(|record| record.removed_at.clone()),
        };
        self.repository
            .sync_installation(tenant_id, organization_id, user_id, record)
            .await
    }

    /// Installation sync without an explicit viewer scope (policy disabled).
    pub async fn sync_installation(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        host_id: &str,
        command: PluginInstallationSyncCommand,
    ) -> PluginsResult<PluginInstallationRecord> {
        self.sync_installation_for_viewer(
            tenant_id,
            organization_id,
            user_id,
            host_id,
            command,
            &all_roles_filter(),
        )
        .await
    }
}

/// Shared service handle used by route states and the API assembly.
pub type SharedPluginsService<R> = std::sync::Arc<PluginsService<R>>;

/// Next position among the children of `parent_id`, leaving room for manual
/// inserts between rows.
fn next_sibling_sort_order(categories: &[PluginCategoryRecord], parent_id: i64) -> i32 {
    categories
        .iter()
        .filter(|record| record.parent_id == parent_id)
        .map(|record| record.sort_order)
        .max()
        .map_or(0, |value| value.saturating_add(10))
}
