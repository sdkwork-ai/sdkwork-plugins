use sdkwork_featured_contract::{FeaturedShelfItemRecord, FeaturedShelfRecord};
use std::collections::{BTreeMap, HashMap};

use sdkwork_id_core::SnowflakeIdGenerator;
use sdkwork_intelligence_plugins_service::{
    FeaturedShelfAccessRecord, PluginCatalogSort, PluginsResult, PluginsServiceError,
};
use sdkwork_plugins_contract::{
    normalize_allowed_role_codes, PluginCategoryRecord, PluginImplementationType,
    PluginInstallStatus, PluginInstallTarget, PluginLifecycleStatus, PluginMarketplaceMetadata,
    PluginMedia, PluginRecord, PluginSummary, PluginVisibility, PublicMarketPublicationRecord,
    VisibilityPolicyRecord,
};
use sdkwork_utils_rust::data_visibility::VisibilityFilter;
use sdkwork_utils_rust::{CatalogViewFilter, LIST_TOTAL_SQL_COLUMN};
use sdkwork_web_bootstrap::CatalogCache;
use sqlx::{PgPool, Postgres, Row, Transaction};

use crate::catalog_snapshot::{page_from_snapshot, PluginCatalogSnapshot};
use crate::entity_ids::{new_plugins_snowflake_id, new_plugins_uuid};
use crate::json_util::{
    string_list_from_json, string_list_to_json, string_map_from_json, string_map_to_json,
    timestamp_to_rfc3339,
};

macro_rules! active_entity_filter {
    () => {
        "deleted_at IS NULL AND lifecycle_status <> 4"
    };
}

macro_rules! catalog_visible_filter {
    () => {
        "deleted_at IS NULL AND lifecycle_status = 1"
    };
}

/// Category gate for catalog reads: a plugin filed under a category whose
/// registry row in the same resolved tenant + organization scope is not
/// `active` stays hidden from the marketplace, exactly like a disabled plugin
/// itself. A plugin with no category code, or a code its own scope does not
/// hold, has no matching row and stays visible (`COALESCE` to active).
macro_rules! plugin_category_active_predicate {
    () => {
        "COALESCE((SELECT pc.lifecycle_status FROM ai_plugin_category pc \
         WHERE pc.tenant_id = ai_plugin.tenant_id \
           AND pc.organization_id = ai_plugin.organization_id \
           AND LOWER(pc.category_code) = LOWER(ai_plugin.category_code) \
           AND pc.deleted_at IS NULL \
         LIMIT 1), 1) = 1"
    };
}

/// The same gate as a plain constant for `format!` statements outside this
/// module (the catalog snapshot fill); `concat!` sites use the macro above.
pub(crate) const PLUGIN_CATEGORY_ACTIVE_PREDICATE: &str = "COALESCE((SELECT pc.lifecycle_status FROM ai_plugin_category pc WHERE pc.tenant_id = ai_plugin.tenant_id AND pc.organization_id = ai_plugin.organization_id AND LOWER(pc.category_code) = LOWER(ai_plugin.category_code) AND pc.deleted_at IS NULL LIMIT 1), 1) = 1";

const ACTIVE_ENTITY_FILTER: &str = active_entity_filter!();

/// Catalog visibility: only `active` rows. The marketplace surface and the
/// admin inventory therefore read the same table through two documented
/// predicates instead of one predicate both callers reinterpret.
pub(crate) const CATALOG_VISIBLE_FILTER: &str = catalog_visible_filter!();

macro_rules! category_columns {
    () => {
        "id, uuid, tenant_id, organization_id, category_code, name, description, name_locales_json, description_locales_json, parent_id, sort_order, icon_ref, tags_json, attributes_json, \
         lifecycle_status, version, created_at, updated_at, created_by, updated_by, deleted_at"
    };
}

macro_rules! plugin_columns {
    () => {
        "id, uuid, tenant_id, organization_id, owner_user_id, plugin_key, name, description, name_locales_json, description_locales_json, icon_url, usage_count, is_featured, featured_order, featured_title_locales_json, featured_description_locales_json, featured_image_url, \
         category_id, category_code, version_label, provider, implementation_type, visibility, \
         manifest_json, source_json, marketplace_metadata_json, install_status, lifecycle_status, tags_json, \
         COALESCE((\
             SELECT jsonb_agg(vg.role_code ORDER BY vg.role_code) \
             FROM plugin_visibility_grant vg \
             WHERE vg.tenant_id = ai_plugin.tenant_id \
               AND vg.organization_id = ai_plugin.organization_id \
               AND vg.resource_id = ai_plugin.id\
         ), '[]') AS allowed_role_codes_json, \
         version, created_at, updated_at, created_by, updated_by, \
         deleted_at, \
         catalog_provider, catalog_url, catalog_page_url, owner_login, npm_package, tarball_url, \
         repository_url, repository_path, repository_ref, registry_version, added_on, stars_count, \
         stars_checked_at, downloads_count, downloads_start, downloads_end, downloads_checked_at, \
         is_deprecated, replaced_by_catalog_url, catalog_revision"
    };
}

const CATEGORY_SELECT: &str = category_columns!();

pub(crate) const PLUGIN_SELECT: &str = plugin_columns!();

/// Keyword predicate for one plugin page: the placeholder holds the nullable
/// `%kw%` pattern, folded once by the caller.
macro_rules! plugin_keyword_predicate {
    ($keyword:literal) => {
        concat!(
            "(",
            $keyword,
            "::text IS NULL OR LOWER(plugin_key) LIKE ",
            $keyword,
            " OR LOWER(name) LIKE ",
            $keyword,
            " OR LOWER(COALESCE(description, '')) LIKE ",
            $keyword,
            " OR LOWER(name_locales_json::text) LIKE ",
            $keyword,
            " OR LOWER(description_locales_json::text) LIKE ",
            $keyword,
            " OR LOWER(COALESCE(category_code, '')) LIKE ",
            $keyword,
            " OR LOWER(tags_json::text) LIKE ",
            $keyword,
            ")"
        )
    };
}

/// Keyword predicate for one category page: the placeholder holds the nullable
/// `%kw%` pattern, folded once by the caller.
macro_rules! category_keyword_predicate {
    ($keyword:literal) => {
        concat!(
            "(",
            $keyword,
            "::text IS NULL OR LOWER(name) LIKE ",
            $keyword,
            " OR LOWER(category_code) LIKE ",
            $keyword,
            " OR LOWER(COALESCE(description, '')) LIKE ",
            $keyword,
            " OR LOWER(name_locales_json::text) LIKE ",
            $keyword,
            " OR LOWER(description_locales_json::text) LIKE ",
            $keyword,
            ")"
        )
    };
}

/// Category half of the catalog view: the placeholder holds the nullable
/// selector.
macro_rules! category_code_predicate {
    ($selector:literal) => {
        concat!(
            "(",
            $selector,
            "::text IS NULL OR LOWER(category_code) = ",
            $selector,
            ")"
        )
    };
}

/// Catalog category scope: the caller's own organization rows plus the
/// verified tenant's tenant-global (`organization_id = 0`) taxonomy through
/// the declared base-data fallback. A live category owned by the caller's
/// organization shadows the tenant-global category with the same code. A
/// TENANT login (`0`) reads only the tenant-global bucket.
macro_rules! catalog_category_scope_predicate {
    ($organization:literal) => {
        concat!(
            "(organization_id = ",
            $organization,
            "::bigint \
             OR (organization_id = 0 AND ",
            $organization,
            "::bigint <> 0 AND NOT EXISTS (\
                 SELECT 1 FROM ai_plugin_category own_category \
                 WHERE own_category.tenant_id = ai_plugin_category.tenant_id \
                   AND own_category.organization_id = ",
            $organization,
            "::bigint \
                   AND LOWER(own_category.category_code) = LOWER(ai_plugin_category.category_code) \
                   AND own_category.deleted_at IS NULL)))"
        )
    };
}

/// Role half of the catalog view: the placeholder holds the caller's role
/// codes.
///
/// An empty scope keeps the all-data view, an empty assignment is open to every
/// role, and a populated scope matches the records naming one of its codes.
macro_rules! plugin_role_predicate {
    ($roles:literal) => {
        concat!(
            "(cardinality(",
            $roles,
            "::text[]) = 0 OR role_restricted = FALSE \
             OR EXISTS (SELECT 1 FROM plugin_visibility_grant preview_grant \
                        WHERE preview_grant.tenant_id = ai_plugin.tenant_id \
                          AND preview_grant.organization_id = ai_plugin.organization_id \
                          AND preview_grant.resource_id = ai_plugin.id \
                          AND preview_grant.role_code = ANY(",
            $roles,
            "::text[])))"
        )
    };
}

/// Consumer role predicate: the policy switch decides whether the grant check
/// participates at all.
macro_rules! plugin_policy_predicate {
    ($enabled:literal, $roles:literal) => {
        concat!(
            "(",
            $enabled,
            "::boolean = FALSE OR role_restricted = FALSE \
             OR EXISTS (SELECT 1 FROM plugin_visibility_grant visibility_grant \
                        WHERE visibility_grant.tenant_id = ai_plugin.tenant_id \
                          AND visibility_grant.organization_id = ai_plugin.organization_id \
                          AND visibility_grant.resource_id = ai_plugin.id \
                          AND visibility_grant.role_code = ANY(",
            $roles,
            "::text[])))"
        )
    };
}

/// Audience predicate for one aliased plugin row: the caller's organization
/// scope (`0` for a TENANT login) and user id are the second and third
/// placeholders. A `private` row is bound to both its owner and the resolved
/// organization so a user cannot carry a private row across organizations.
macro_rules! plugin_visibility_predicate {
    ($alias:literal, $organization:literal, $user:literal) => {
        concat!(
            "(",
            $alias,
            ".visibility IN ('tenant', 'public') \
             OR (",
            $alias,
            ".visibility = 'organization' AND ",
            $alias,
            ".organization_id = ",
            $organization,
            "::bigint) \
             OR (",
            $alias,
            ".visibility = 'private' AND ",
            $alias,
            ".organization_id = ",
            $organization,
            "::bigint AND ",
            $alias,
            ".owner_user_id = ",
            $user,
            "::bigint))"
        )
    };
}

/// Catalog access scope: the first placeholder is the caller's organization
/// scope and the second the caller's user id.
///
/// The app marketplace combines the caller's own organization catalog with the
/// verified tenant's tenant-global catalog (`organization_id = 0`) through the
/// declared base-data fallback in `specs/organization-global-fallback.json`.
/// An active live row in the caller's organization shadows the tenant-global
/// row with the same plugin key, so an organization-owned import replaces its
/// public counterpart instead of duplicating it. A TENANT login (`0`) still
/// reads only the tenant-global bucket; another organization's rows are never
/// included. The admin inventory deliberately does not apply this predicate.
macro_rules! plugin_catalog_scope_predicate {
    ($organization:literal, $user:literal) => {
        concat!(
            "((organization_id = ",
            $organization,
            "::bigint \
             OR (organization_id = 0 AND ",
            $organization,
            "::bigint <> 0 AND NOT EXISTS (\
                 SELECT 1 FROM ai_plugin own_plugin \
                 WHERE own_plugin.tenant_id = ai_plugin.tenant_id \
                   AND own_plugin.organization_id = ",
            $organization,
            "::bigint \
                   AND own_plugin.plugin_key = ai_plugin.plugin_key \
                   AND own_plugin.deleted_at IS NULL \
                   AND own_plugin.lifecycle_status = 1))) \
             AND ",
            plugin_visibility_predicate!("ai_plugin", $organization, $user),
            ")"
        )
    };
}

/// Shared admin plugin filter predicates for the paginated list and the
/// summary aggregate. Both statements read one predicate source, so the
/// summary's `total` is counted from exactly the set the list page cuts from.
/// The caller's resolved organization is bound exactly (no tenant-global or
/// all-organization widening); the admin inventory keeps no catalog visibility
/// scope.
macro_rules! admin_plugin_filter_predicates {
    ($tenant:literal, $keyword:literal, $category:literal, $roles:literal, $lifecycle:literal, $organization:literal) => {
        concat!(
            "tenant_id = ",
            $tenant,
            " AND organization_id = ",
            $organization,
            " AND ",
            active_entity_filter!(),
            " AND ",
            plugin_keyword_predicate!($keyword),
            " AND ",
            category_code_predicate!($category),
            " AND ",
            plugin_role_predicate!($roles),
            " AND (",
            $lifecycle,
            "::smallint IS NULL OR lifecycle_status = ",
            $lifecycle,
            ")"
        )
    };
}

/// Admin plugin page: one statement whose window count comes from the same
/// filtered set the page is cut from. Admin listings are tenant-wide and keep
/// no catalog visibility scope. When the caller supplies no explicit order the
/// page is newest-first by creation, with the id as the stable tie-break.
const PLUGIN_PAGE_SQL_ADMIN: &str = concat!(
    "SELECT ",
    plugin_columns!(),
    ", COUNT(*) OVER() AS __list_total FROM ai_plugin WHERE ",
    admin_plugin_filter_predicates!("$1", "$2", "$3", "$4", "$7", "$8"),
    " ORDER BY created_at DESC, id DESC LIMIT $5 OFFSET $6"
);

/// Public-market plugin page: active tenant-global (`organization_id = 0`)
/// catalog rows of the verified tenant, excluding `private` rows. Bind order:
/// tenant, keyword, category, roles, limit, offset.
const PLUGIN_PAGE_SQL_PUBLIC: &str = concat!(
    "SELECT ",
    plugin_columns!(),
    ", COUNT(*) OVER() AS __list_total FROM ai_plugin WHERE ",
    "tenant_id = $1 AND organization_id = 0 AND ",
    catalog_visible_filter!(),
    " AND visibility <> 'private' AND ",
    plugin_keyword_predicate!("$2"),
    " AND ",
    category_code_predicate!("$3"),
    " AND ",
    plugin_role_predicate!("$4"),
    " AND ",
    plugin_category_active_predicate!(),
    " ORDER BY created_at DESC, id DESC LIMIT $5 OFFSET $6"
);

/// Admin plugin summary: counts over every matching row in the caller's
/// tenant and resolved organization scope, never over one page. The predicate
/// list is shared with `PLUGIN_PAGE_SQL_ADMIN`, and the soft-deleted filter is
/// its `active_entity_filter!()` half, so the summary total equals the list
/// total for the same filters.
const PLUGIN_SUMMARY_SQL_ADMIN: &str = concat!(
    "SELECT COUNT(*) AS total, ",
    "COUNT(*) FILTER (WHERE lifecycle_status = 1) AS active, ",
    "COUNT(*) FILTER (WHERE lifecycle_status = 0) AS draft, ",
    "COUNT(*) FILTER (WHERE is_featured) AS featured ",
    "FROM ai_plugin WHERE ",
    admin_plugin_filter_predicates!("$1", "$2", "$3", "$4", "$5", "$6")
);

/// Catalog page predicates: the marketplace reads only `active` rows, inside
/// the caller's visibility scope and filed under an active (or unregistered)
/// category, so a page never includes admin-only, out-of-scope or
/// closed-category rows. Bind order: tenant, organization, user, keyword,
/// category, policy switch, roles; a page statement then binds its window.
macro_rules! catalog_page_where {
    () => {
        concat!(
            " FROM ai_plugin WHERE tenant_id = $1 AND ",
            catalog_visible_filter!(),
            " AND ",
            plugin_catalog_scope_predicate!("$2", "$3"),
            " AND ",
            plugin_keyword_predicate!("$4"),
            " AND ",
            category_code_predicate!("$5"),
            " AND ",
            plugin_policy_predicate!("$6", "$7"),
            " AND ",
            plugin_category_active_predicate!()
        )
    };
}

/// Newest-first catalog page, the marketplace default.
///
/// The order is static so it matches `idx_ai_plugin_catalog_newest` exactly: a
/// parameterised `CASE` order (or a `NULLS LAST` modifier PostgreSQL cannot
/// serve from a `DESC` index) forces a top-N sort and a temp spill instead.
const PLUGIN_CATALOG_PAGE_SQL_NEWEST: &str = concat!(
    "SELECT ",
    plugin_columns!(),
    catalog_page_where!(),
    " ORDER BY updated_at DESC, plugin_key ASC LIMIT $8 OFFSET $9"
);

/// Usage-ranked catalog page, served by `idx_ai_plugin_catalog_usage`.
const PLUGIN_CATALOG_PAGE_SQL_USAGE: &str = concat!(
    "SELECT ",
    plugin_columns!(),
    catalog_page_where!(),
    " ORDER BY usage_count DESC, updated_at DESC, plugin_key ASC LIMIT $8 OFFSET $9"
);

/// Featured-placement catalog page, served by
/// `idx_ai_plugin_catalog_featured_order`.
const PLUGIN_CATALOG_PAGE_SQL_FEATURED: &str = concat!(
    "SELECT ",
    plugin_columns!(),
    catalog_page_where!(),
    " AND is_featured ORDER BY featured_order ASC, plugin_key ASC LIMIT $8 OFFSET $9"
);

/// Exact total of one caller-scoped page's filtered set (audience, keyword,
/// category, featured placement and role policy included).
const PLUGIN_CATALOG_COUNT_SQL: &str =
    concat!("SELECT COUNT(*) AS __catalog_total", catalog_page_where!());

/// Total of one featured page; the featured shelf is a static predicate, so it
/// needs its own count statement instead of a bound flag.
const PLUGIN_CATALOG_COUNT_FEATURED_SQL: &str = concat!(
    "SELECT COUNT(*) AS __catalog_total",
    catalog_page_where!(),
    " AND is_featured"
);

/// Rewrites one tenant's state row and bumps its revision in one statement.
///
/// `item_count` is the tenant's whole catalog-visible size; the marketplace
/// page total is counted from the caller-scoped predicates instead. The row is
/// derived data and its revision drives the catalog snapshot generation.
const CATALOG_STATE_REFRESH_SQL: &str = concat!(
    "INSERT INTO plugin_catalog_state (tenant_id, revision, item_count, refreshed_at) ",
    "SELECT $1, 1, COUNT(*), CURRENT_TIMESTAMP FROM ai_plugin WHERE tenant_id = $1 AND ",
    catalog_visible_filter!(),
    " AND ",
    plugin_category_active_predicate!(),
    " ON CONFLICT (tenant_id) DO UPDATE SET ",
    "revision = plugin_catalog_state.revision + 1, ",
    "item_count = EXCLUDED.item_count, ",
    "refreshed_at = CURRENT_TIMESTAMP"
);

/// Tenant-wide bulk plugin status flip: one statement moves every live row
/// at the source status (`$2`) to the target status (`$3`), optionally
/// narrowed to one normalized category code (`$4`). Rows already at the
/// target are untouched, so a repeated call is a no-op reporting zero. The
/// `(tenant_id, lifecycle_status)` index serves the tenant + source seek.
const PLUGIN_SET_STATUS_SQL: &str = r#"
    UPDATE ai_plugin
    SET lifecycle_status = $3, version = version + 1,
        updated_at = CURRENT_TIMESTAMP, updated_by = $5
    WHERE tenant_id = $1 AND organization_id = $6
      AND deleted_at IS NULL AND lifecycle_status = $2
      AND ($4::text IS NULL OR LOWER(category_code) = $4)
"#;

/// Tenant-wide bulk category status flip, scoped to the caller's own tenant
/// rows: platform rows at tenant `0` are shared registry rows.
const CATEGORY_SET_STATUS_SQL: &str = r#"
    UPDATE ai_plugin_category
    SET lifecycle_status = $3, version = version + 1,
        updated_at = CURRENT_TIMESTAMP, updated_by = $4
    WHERE tenant_id = $1 AND organization_id = $5
      AND deleted_at IS NULL AND lifecycle_status = $2
"#;

/// Admin category page; categories carry no role list, so the page predicate
/// stops after the keyword and the selector. The administrator-managed
/// `sort_order` remains the configured order; ties fall back to newest-first
/// creation with the id as the stable tie-break.
const CATEGORY_PAGE_SQL_ADMIN: &str = concat!(
    "SELECT ",
    category_columns!(),
    ", COUNT(*) OVER() AS __list_total FROM ai_plugin_category ",
    "WHERE tenant_id = $1 AND organization_id = $7 AND ",
    active_entity_filter!(),
    " AND ",
    category_keyword_predicate!("$2"),
    " AND ",
    category_code_predicate!("$3"),
    " AND ($6::smallint IS NULL OR lifecycle_status = $6)",
    " ORDER BY sort_order ASC, created_at DESC, id DESC LIMIT $4 OFFSET $5"
);

/// Catalog category page: only `active` rows are counted and returned. The
/// caller's own categories and the tenant-global taxonomy are combined through
/// the declared base-data fallback, with an organization-owned code shadowing
/// the same tenant-global code.
const CATEGORY_PAGE_SQL_CATALOG: &str = concat!(
    "SELECT ",
    category_columns!(),
    ", COUNT(*) OVER() AS __list_total FROM ai_plugin_category ",
    "WHERE tenant_id = $1 AND ",
    catalog_category_scope_predicate!("$6"),
    " AND ",
    catalog_visible_filter!(),
    " AND ",
    category_keyword_predicate!("$2"),
    " AND ",
    category_code_predicate!("$3"),
    " ORDER BY sort_order ASC, category_code ASC LIMIT $4 OFFSET $5"
);

/// Case-folded `%keyword%` pattern bound to the keyword placeholders; `None`
/// keeps the unfiltered view.
fn keyword_pattern(keyword: Option<&str>) -> Option<String> {
    keyword
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| format!("%{}%", value.to_lowercase()))
}

/// Reads the `COUNT(*) OVER()` total from the first row and maps the page.
///
/// The window counts the whole filtered set, so an in-range page carries the
/// exact total. A page past the end has no row to carry it and reports zero
/// here; the paged readers re-read the first row of the same query in that case
/// so `pageInfo.totalItems` never depends on the requested page.
///
/// The marketplace catalog does not use this: its page carries no window count
/// and reads its total from [`catalog_page_total`].
fn page<T>(
    rows: Vec<sqlx::postgres::PgRow>,
    mapper: fn(&sqlx::postgres::PgRow) -> PluginsResult<T>,
) -> PluginsResult<(Vec<T>, i64)> {
    let total = rows
        .first()
        .and_then(|row| row.try_get::<i64, _>(LIST_TOTAL_SQL_COLUMN).ok())
        .unwrap_or(0);
    let items = rows.iter().map(mapper).collect::<PluginsResult<Vec<_>>>()?;
    Ok((items, total))
}

/// The page statement of one catalog shape.
///
/// `featured_only` and the requested order are resolved here, in Rust, so the
/// statement keeps a static `ORDER BY` an index can serve. A `CASE` order would
/// re-introduce the sort (and its temp spill) this repository exists to avoid.
fn catalog_page_sql(featured_only: bool, sort: PluginCatalogSort) -> &'static str {
    match (featured_only, sort) {
        (true, _) => PLUGIN_CATALOG_PAGE_SQL_FEATURED,
        (false, PluginCatalogSort::UsageCountDesc) => PLUGIN_CATALOG_PAGE_SQL_USAGE,
        (false, PluginCatalogSort::UpdatedAtDesc) => PLUGIN_CATALOG_PAGE_SQL_NEWEST,
    }
}

/// True when a catalog page narrows the tenant's catalog beyond the full,
/// unfiltered snapshot shape.
///
/// The snapshot holds the whole tenant catalog-visible set, so a keyword, a
/// category selector, the featured shelf or the role policy selects a different
/// set and keeps the statement path.
pub(crate) fn catalog_page_is_narrowed(
    keyword: Option<&str>,
    filter: &CatalogViewFilter,
    featured_only: bool,
    visibility: &VisibilityFilter,
) -> bool {
    keyword_pattern(keyword).is_some()
        || filter.category_code().is_some()
        || featured_only
        || visibility.is_enabled()
}

/// The exact `total_items` of one catalog page.
///
/// The total is always the `COUNT(*)` of the page's own predicates — tenant,
/// lifecycle/category gates, caller organization/owner audience, keyword,
/// category and role policy. The maintained
/// `plugin_catalog_state.item_count` counts every organization's and owner's
/// catalog row of the tenant, so it can never answer a caller-scoped page: even
/// an unfiltered tenant page may hide another organization's or another owner's
/// rows. Counting the same predicate set keeps `total_items`, `total_pages` and
/// `has_more` derived from exactly the set the page cuts from.
async fn catalog_page_total(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    filter: &CatalogViewFilter,
    featured_only: bool,
    keyword: Option<&str>,
    visibility: &VisibilityFilter,
) -> PluginsResult<i64> {
    let row = sqlx::query(if featured_only {
        PLUGIN_CATALOG_COUNT_FEATURED_SQL
    } else {
        PLUGIN_CATALOG_COUNT_SQL
    })
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(user_id as i64)
    .bind(keyword_pattern(keyword))
    .bind(filter.category_code())
    .bind(visibility.is_enabled())
    .bind(visibility.viewer().role_codes().to_vec())
    .fetch_one(pool)
    .await
    .map_err(map_sqlx)?;
    row.try_get::<i64, _>("__catalog_total").map_err(map_sqlx)
}

/// Rewrites one tenant's catalog state row after a plugin write.
///
/// Best-effort by design: the row is derived data kept for the snapshot
/// generation, so a plugin write must not fail because its refresh did. A
/// failed refresh leaves the previous generation and count.
async fn refresh_catalog_state(pool: &PgPool, tenant_id: u64) {
    let result = sqlx::query(CATALOG_STATE_REFRESH_SQL)
        .bind(tenant_id as i64)
        .execute(pool)
        .await;
    if let Err(error) = result {
        tracing::warn!(
            tenant_id,
            error = %error,
            "refreshing the plugin catalog state row failed; the snapshot generation stays at its previous value"
        );
    }
}

fn map_sqlx(error: sqlx::Error) -> PluginsServiceError {
    PluginsServiceError::Repository(error.to_string())
}

fn resolve_entity_id(generator: &SnowflakeIdGenerator, id: i64) -> i64 {
    if id == 0 {
        new_plugins_snowflake_id(generator)
    } else {
        id
    }
}

fn resolve_entity_uuid(uuid: &str) -> String {
    if uuid.is_empty() {
        new_plugins_uuid()
    } else {
        uuid.to_string()
    }
}

fn read_json_string(row: &sqlx::postgres::PgRow, field: &str) -> PluginsResult<String> {
    let value: serde_json::Value = row
        .try_get::<serde_json::Value, _>(field)
        .map_err(map_sqlx)?;
    serde_json::to_string(&value).map_err(|error| {
        PluginsServiceError::Repository(format!("encode {field} json failed: {error}"))
    })
}

fn map_implementation(value: &str) -> PluginsResult<PluginImplementationType> {
    PluginImplementationType::parse(value).ok_or_else(|| {
        PluginsServiceError::Repository(format!("invalid implementation_type: {value}"))
    })
}

fn map_visibility(value: &str) -> PluginsResult<PluginVisibility> {
    PluginVisibility::parse(value)
        .ok_or_else(|| PluginsServiceError::Repository(format!("invalid visibility: {value}")))
}

fn map_install_status(value: &str) -> PluginsResult<PluginInstallStatus> {
    PluginInstallStatus::parse(value)
        .ok_or_else(|| PluginsServiceError::Repository(format!("invalid install_status: {value}")))
}

fn map_lifecycle(value: i16) -> PluginsResult<PluginLifecycleStatus> {
    PluginLifecycleStatus::from_db_code(value).ok_or_else(|| {
        PluginsServiceError::Repository(format!("invalid lifecycle status: {value}"))
    })
}

/// Reads an optional `DATE` column as an ISO `YYYY-MM-DD` string.
fn optional_date_column(row: &sqlx::postgres::PgRow, field: &str) -> PluginsResult<Option<String>> {
    let value = row
        .try_get::<Option<chrono::NaiveDate>, _>(field)
        .map_err(map_sqlx)?;
    Ok(value.map(|date| date.format("%Y-%m-%d").to_string()))
}

/// Reads an optional `TIMESTAMPTZ` column as an RFC 3339 string.
fn optional_timestamp_column(
    row: &sqlx::postgres::PgRow,
    field: &str,
) -> PluginsResult<Option<String>> {
    let value = row
        .try_get::<Option<chrono::DateTime<chrono::Utc>>, _>(field)
        .map_err(map_sqlx)?;
    Ok(value.map(timestamp_to_rfc3339))
}

/// Parses the wire `YYYY-MM-DD` form back into the SQL `DATE` type.
fn parse_date(value: Option<&String>, field: &str) -> PluginsResult<Option<chrono::NaiveDate>> {
    match value
        .map(|text| text.trim())
        .filter(|text| !text.is_empty())
    {
        None => Ok(None),
        Some(text) => chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d")
            .map(Some)
            .map_err(|error| {
                PluginsServiceError::InvalidArgument(format!(
                    "{field} must be an ISO date (YYYY-MM-DD): {error}"
                ))
            }),
    }
}

/// Parses the wire RFC 3339 form back into the SQL `TIMESTAMPTZ` type.
fn parse_timestamp(
    value: Option<&String>,
    field: &str,
) -> PluginsResult<Option<chrono::DateTime<chrono::Utc>>> {
    match value
        .map(|text| text.trim())
        .filter(|text| !text.is_empty())
    {
        None => Ok(None),
        Some(text) => chrono::DateTime::parse_from_rfc3339(text)
            .map(|timestamp| Some(timestamp.with_timezone(&chrono::Utc)))
            .map_err(|error| {
                PluginsServiceError::InvalidArgument(format!(
                    "{field} must be an RFC 3339 timestamp: {error}"
                ))
            }),
    }
}

/// Normalized catalog provider written by the create path; the column keeps
/// its `sdkwork` default and rejects an empty string.
fn catalog_provider_value(record: &PluginRecord) -> &str {
    let provider = record.catalog_provider.trim();
    if provider.is_empty() {
        "sdkwork"
    } else {
        provider
    }
}

/// Child collections of a batch of plugins, keyed by plugin id.
#[derive(Default)]
struct PluginChildren {
    install_targets: HashMap<i64, Vec<PluginInstallTarget>>,
    media: HashMap<i64, Vec<PluginMedia>>,
    capabilities: HashMap<i64, Vec<String>>,
    capability_red_lines: HashMap<i64, Vec<String>>,
}

/// Batched child reads for one page of plugins: one statement per child table
/// with `plugin_id = ANY($2)`, so a page costs three round trips instead of
/// three per record.
async fn load_plugin_children(
    pool: &PgPool,
    tenant_id: u64,
    organization_ids: &[i64],
    plugin_ids: &[i64],
) -> PluginsResult<PluginChildren> {
    let mut children = PluginChildren::default();

    let target_rows = sqlx::query(
        "SELECT plugin_id, target_kind, target_spec, package_name, package_version, is_default \
         FROM ai_plugin_install_target \
         WHERE tenant_id = $1 AND organization_id = ANY($2) AND plugin_id = ANY($3) AND deleted_at IS NULL \
         ORDER BY plugin_id ASC, source_priority ASC, target_kind ASC, target_spec ASC",
    )
    .bind(tenant_id as i64)
    .bind(organization_ids)
    .bind(plugin_ids)
    .fetch_all(pool)
    .await
    .map_err(map_sqlx)?;
    for row in &target_rows {
        let plugin_id: i64 = row.try_get("plugin_id").map_err(map_sqlx)?;
        children
            .install_targets
            .entry(plugin_id)
            .or_default()
            .push(PluginInstallTarget {
                kind: row.try_get("target_kind").map_err(map_sqlx)?,
                spec: row.try_get("target_spec").map_err(map_sqlx)?,
                package_name: row.try_get("package_name").map_err(map_sqlx)?,
                package_version: row.try_get("package_version").map_err(map_sqlx)?,
                is_default: row.try_get("is_default").map_err(map_sqlx)?,
            });
    }

    let media_rows = sqlx::query(
        "SELECT plugin_id, media_kind, url, sort_order \
         FROM ai_plugin_media \
         WHERE tenant_id = $1 AND organization_id = ANY($2) AND plugin_id = ANY($3) AND deleted_at IS NULL \
         ORDER BY plugin_id ASC, media_kind ASC, sort_order ASC",
    )
    .bind(tenant_id as i64)
    .bind(organization_ids)
    .bind(plugin_ids)
    .fetch_all(pool)
    .await
    .map_err(map_sqlx)?;
    for row in &media_rows {
        let plugin_id: i64 = row.try_get("plugin_id").map_err(map_sqlx)?;
        children
            .media
            .entry(plugin_id)
            .or_default()
            .push(PluginMedia {
                kind: row.try_get("media_kind").map_err(map_sqlx)?,
                url: row.try_get("url").map_err(map_sqlx)?,
                sort_order: row.try_get("sort_order").map_err(map_sqlx)?,
            });
    }

    let capability_rows = sqlx::query(
        "SELECT plugin_id, disclosure_kind, capability_code \
         FROM ai_plugin_capability \
         WHERE tenant_id = $1 AND organization_id = ANY($2) AND plugin_id = ANY($3) AND deleted_at IS NULL \
         ORDER BY plugin_id ASC, disclosure_kind ASC, sort_order ASC, capability_code ASC",
    )
    .bind(tenant_id as i64)
    .bind(organization_ids)
    .bind(plugin_ids)
    .fetch_all(pool)
    .await
    .map_err(map_sqlx)?;
    for row in &capability_rows {
        let plugin_id: i64 = row.try_get("plugin_id").map_err(map_sqlx)?;
        let disclosure_kind: String = row.try_get("disclosure_kind").map_err(map_sqlx)?;
        let code: String = row.try_get("capability_code").map_err(map_sqlx)?;
        if disclosure_kind == "red_line" {
            children
                .capability_red_lines
                .entry(plugin_id)
                .or_default()
                .push(code);
        } else {
            children
                .capabilities
                .entry(plugin_id)
                .or_default()
                .push(code);
        }
    }

    Ok(children)
}

/// Maps the batched child rows back onto their plugin records. A plugin
/// without a stored default target keeps `install_target: None`, which is what
/// makes the service fall back to metadata derivation for legacy rows.
fn apply_plugin_children(records: &mut [PluginRecord], mut children: PluginChildren) {
    for record in records.iter_mut() {
        if let Some(targets) = children.install_targets.remove(&record.id) {
            record.install_target = targets.iter().find(|target| target.is_default).cloned();
            record.install_targets = targets;
        }
        if let Some(media) = children.media.remove(&record.id) {
            record.media = media;
        }
        if let Some(capabilities) = children.capabilities.remove(&record.id) {
            record.capabilities = capabilities;
        }
        if let Some(red_lines) = children.capability_red_lines.remove(&record.id) {
            record.capability_red_lines = red_lines;
        }
    }
}

async fn hydrate_plugin_children(
    pool: &PgPool,
    tenant_id: u64,
    records: &mut [PluginRecord],
) -> PluginsResult<()> {
    if records.is_empty() {
        return Ok(());
    }
    let plugin_ids = records.iter().map(|record| record.id).collect::<Vec<_>>();
    let mut organization_ids = records
        .iter()
        .map(|record| record.organization_id as i64)
        .collect::<Vec<_>>();
    organization_ids.sort_unstable();
    organization_ids.dedup();
    let children = load_plugin_children(pool, tenant_id, &organization_ids, &plugin_ids).await?;
    apply_plugin_children(records, children);
    Ok(())
}

fn row_to_category(row: &sqlx::postgres::PgRow) -> PluginsResult<PluginCategoryRecord> {
    let tags_json = row
        .try_get::<serde_json::Value, _>("tags_json")
        .map_err(map_sqlx)?;
    let attributes_json = row
        .try_get::<serde_json::Value, _>("attributes_json")
        .map_err(map_sqlx)?;
    Ok(PluginCategoryRecord {
        id: row.try_get::<i64, _>("id").map_err(map_sqlx)?,
        uuid: row.try_get("uuid").map_err(map_sqlx)?,
        organization_id: row.try_get::<i64, _>("organization_id").map_err(map_sqlx)? as u64,
        category_code: row.try_get("category_code").map_err(map_sqlx)?,
        name: row.try_get("name").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        name_locales: row.try_get("name_locales_json").map_err(map_sqlx)?,
        description_locales: row.try_get("description_locales_json").map_err(map_sqlx)?,
        parent_id: row.try_get::<i64, _>("parent_id").map_err(map_sqlx)?,
        sort_order: row.try_get("sort_order").map_err(map_sqlx)?,
        icon_ref: row.try_get("icon_ref").map_err(map_sqlx)?,
        tags: string_list_from_json(tags_json.to_string().as_str(), "tags_json")?,
        attributes: string_map_from_json(attributes_json.to_string().as_str(), "attributes_json")?,
        lifecycle_status: map_lifecycle(row.try_get("lifecycle_status").map_err(map_sqlx)?)?,
        version: row.try_get::<i64, _>("version").map_err(map_sqlx)?,
        created_at: timestamp_to_rfc3339(row.try_get("created_at").map_err(map_sqlx)?),
        updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
    })
}

pub(crate) fn row_to_plugin(row: &sqlx::postgres::PgRow) -> PluginsResult<PluginRecord> {
    Ok(PluginRecord {
        id: row.try_get::<i64, _>("id").map_err(map_sqlx)?,
        uuid: row.try_get("uuid").map_err(map_sqlx)?,
        organization_id: row.try_get::<i64, _>("organization_id").map_err(map_sqlx)? as u64,
        owner_user_id: row.try_get::<i64, _>("owner_user_id").map_err(map_sqlx)? as u64,
        plugin_key: row.try_get("plugin_key").map_err(map_sqlx)?,
        name: row.try_get("name").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        name_locales: row.try_get("name_locales_json").map_err(map_sqlx)?,
        description_locales: row.try_get("description_locales_json").map_err(map_sqlx)?,
        icon_url: row.try_get("icon_url").map_err(map_sqlx)?,
        usage_count: row
            .try_get::<i64, _>("usage_count")
            .map_err(map_sqlx)?
            .max(0) as u64,
        featured: row.try_get("is_featured").map_err(map_sqlx)?,
        featured_order: row.try_get("featured_order").map_err(map_sqlx)?,
        featured_title_locales: row
            .try_get("featured_title_locales_json")
            .map_err(map_sqlx)?,
        featured_description_locales: row
            .try_get("featured_description_locales_json")
            .map_err(map_sqlx)?,
        featured_image_url: row.try_get("featured_image_url").map_err(map_sqlx)?,
        category_id: row
            .try_get::<Option<i64>, _>("category_id")
            .map_err(map_sqlx)?,
        category_code: row.try_get("category_code").map_err(map_sqlx)?,
        version_label: row.try_get("version_label").map_err(map_sqlx)?,
        provider: row.try_get("provider").map_err(map_sqlx)?,
        implementation_type: map_implementation(
            row.try_get::<String, _>("implementation_type")
                .map_err(map_sqlx)?
                .as_str(),
        )?,
        visibility: map_visibility(
            row.try_get::<String, _>("visibility")
                .map_err(map_sqlx)?
                .as_str(),
        )?,
        manifest: row.try_get("manifest_json").map_err(map_sqlx)?,
        source: row
            .try_get::<Option<serde_json::Value>, _>("source_json")
            .map_err(map_sqlx)?
            .map(serde_json::from_value)
            .transpose()
            .map_err(|error| {
                PluginsServiceError::Repository(format!("invalid source_json: {error}"))
            })?,
        marketplace_metadata: decode_marketplace_metadata(row)?,
        catalog_provider: row.try_get("catalog_provider").map_err(map_sqlx)?,
        catalog_url: row.try_get("catalog_url").map_err(map_sqlx)?,
        catalog_page_url: row.try_get("catalog_page_url").map_err(map_sqlx)?,
        owner_login: row.try_get("owner_login").map_err(map_sqlx)?,
        npm_package: row.try_get("npm_package").map_err(map_sqlx)?,
        tarball_url: row.try_get("tarball_url").map_err(map_sqlx)?,
        repository_url: row.try_get("repository_url").map_err(map_sqlx)?,
        repository_path: row.try_get("repository_path").map_err(map_sqlx)?,
        repository_ref: row.try_get("repository_ref").map_err(map_sqlx)?,
        registry_version: row.try_get("registry_version").map_err(map_sqlx)?,
        added_on: optional_date_column(row, "added_on")?,
        stars_count: row
            .try_get::<i64, _>("stars_count")
            .map_err(map_sqlx)?
            .max(0) as u64,
        stars_checked_at: optional_timestamp_column(row, "stars_checked_at")?,
        downloads_count: row
            .try_get::<i64, _>("downloads_count")
            .map_err(map_sqlx)?
            .max(0) as u64,
        downloads_start: optional_date_column(row, "downloads_start")?,
        downloads_end: optional_date_column(row, "downloads_end")?,
        downloads_checked_at: optional_timestamp_column(row, "downloads_checked_at")?,
        is_deprecated: row.try_get("is_deprecated").map_err(map_sqlx)?,
        replaced_by_catalog_url: row.try_get("replaced_by_catalog_url").map_err(map_sqlx)?,
        catalog_revision: row.try_get("catalog_revision").map_err(map_sqlx)?,
        // Child collections are hydrated in one batched read per page by
        // `hydrate_plugin_children`; a single row decode starts empty.
        install_target: None,
        install_targets: Vec::new(),
        media: Vec::new(),
        capabilities: Vec::new(),
        capability_red_lines: Vec::new(),
        install_status: map_install_status(
            row.try_get::<String, _>("install_status")
                .map_err(map_sqlx)?
                .as_str(),
        )?,
        tags: string_list_from_json(read_json_string(row, "tags_json")?.as_str(), "tags_json")?,
        allowed_role_codes: string_list_from_json(
            read_json_string(row, "allowed_role_codes_json")?.as_str(),
            "allowed_role_codes_json",
        )?,
        lifecycle_status: map_lifecycle(row.try_get("lifecycle_status").map_err(map_sqlx)?)?,
        version: row.try_get::<i64, _>("version").map_err(map_sqlx)?,
        created_at: timestamp_to_rfc3339(row.try_get("created_at").map_err(map_sqlx)?),
        updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
    })
}

/// Reads the curated registry projection of one plugin.
///
/// `marketplace_metadata_json` stores the upstream registry entry verbatim, so
/// a shape this build cannot read (an unknown number encoding, a truncated
/// import) is a data-quality signal about one catalog row — never a reason to
/// fail the page that carries it. The plugin still lists with
/// `marketplace_metadata = None` and the rejection is reported here.
fn decode_marketplace_metadata(
    row: &sqlx::postgres::PgRow,
) -> PluginsResult<Option<PluginMarketplaceMetadata>> {
    let Some(value) = row
        .try_get::<Option<serde_json::Value>, _>("marketplace_metadata_json")
        .map_err(map_sqlx)?
    else {
        return Ok(None);
    };
    match serde_json::from_value(value) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) => {
            let plugin_key = row
                .try_get::<String, _>("plugin_key")
                .unwrap_or_else(|_| "<unknown>".to_string());
            tracing::warn!(
                plugin_key = %plugin_key,
                error = %error,
                "stored marketplace metadata is not a readable projection; the plugin is listed without it"
            );
            Ok(None)
        }
    }
}

pub async fn list_categories(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
) -> PluginsResult<Vec<PluginCategoryRecord>> {
    let query = format!(
        r#"
        SELECT {CATEGORY_SELECT}
        FROM ai_plugin_category
        WHERE tenant_id = $1 AND organization_id = $2 AND {ACTIVE_ENTITY_FILTER}
        ORDER BY sort_order ASC, created_at DESC, id DESC
        "#
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    rows.iter().map(row_to_category).collect()
}

/// Catalog-visible categories: only `active` rows, in registry order.
///
/// The marketplace surface lists the taxonomy a visitor can file against;
/// draft, disabled and archived categories stay admin-only through
/// [`ACTIVE_ENTITY_FILTER`] on [`list_categories`].
pub async fn list_catalog_categories(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
) -> PluginsResult<Vec<PluginCategoryRecord>> {
    let query = format!(
        r#"
        SELECT {CATEGORY_SELECT}
        FROM ai_plugin_category
        WHERE tenant_id = $1
          AND {scope}
          AND {CATALOG_VISIBLE_FILTER}
        ORDER BY sort_order ASC, category_code ASC
        "#,
        scope = catalog_category_scope_predicate!("$2")
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    rows.iter().map(row_to_category).collect()
}

/// Parse a JSON column into a value, naming the field in the error.
fn json_from_text(input: &str, field: &str) -> PluginsResult<serde_json::Value> {
    serde_json::from_str(input)
        .map_err(|error| PluginsServiceError::Repository(format!("invalid {field} json: {error}")))
}

/// Place or replace one shelf and its member set.
///
/// The shelf row is upserted on its natural key, then the member set is replaced:
/// members still listed are updated, members no longer listed are removed, and a
/// removal is the same request as an edit. Everything runs in one transaction so a
/// reader never sees a shelf with half of its members.
pub async fn upsert_featured_shelf(
    pool: &PgPool,
    id_generator: &SnowflakeIdGenerator,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    command: &sdkwork_intelligence_plugins_service::UpsertFeaturedShelfCommand,
) -> PluginsResult<FeaturedShelfRecord> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let id = new_plugins_snowflake_id(id_generator);
    let visibility = command.visibility.as_deref().unwrap_or("public");
    let roles = string_list_to_json(&command.allowed_role_codes, "featured shelf roles")?;
    let title_locales = serde_json::to_string(&command.title_locales).map_err(|error| {
        PluginsServiceError::Repository(format!("encode featured title locales: {error}"))
    })?;
    let description_locales =
        serde_json::to_string(&command.description_locales).map_err(|error| {
            PluginsServiceError::Repository(format!("encode featured description locales: {error}"))
        })?;

    let row = sqlx::query(
        r#"
        INSERT INTO ai_featured_shelf (
            id, uuid, tenant_id, organization_id, shelf_code, scope, kind, title, description,
            title_locales_json, description_locales_json, artwork_url, sort_order, visibility,
            allowed_role_codes_json, version, created_by, updated_by
        )
        VALUES ($1, $2, $3, $16, $4, $5, $6, $7, $8, $9::jsonb, $10::jsonb, $11, $12, $13, $14::jsonb, 1, $15, $15)
        ON CONFLICT (tenant_id, organization_id, scope, shelf_code) DO UPDATE SET
            kind = EXCLUDED.kind,
            title = EXCLUDED.title,
            description = EXCLUDED.description,
            title_locales_json = EXCLUDED.title_locales_json,
            description_locales_json = EXCLUDED.description_locales_json,
            artwork_url = EXCLUDED.artwork_url,
            sort_order = EXCLUDED.sort_order,
            visibility = EXCLUDED.visibility,
            allowed_role_codes_json = EXCLUDED.allowed_role_codes_json,
            lifecycle_status = 1,
            deleted_at = NULL,
            version = ai_featured_shelf.version + 1,
            updated_at = CURRENT_TIMESTAMP,
            updated_by = EXCLUDED.updated_by
        RETURNING id, uuid, shelf_code, scope, kind, title, description,
                  title_locales_json::text AS title_locales_json,
                  description_locales_json::text AS description_locales_json,
                  artwork_url, sort_order
        "#,
    )
    .bind(id)
    .bind(new_plugins_uuid())
    .bind(tenant_id as i64)
    .bind(command.shelf_code.as_str())
    .bind(command.scope.as_str())
    .bind(command.kind.as_str())
    .bind(command.title.as_str())
    .bind(command.description.as_deref())
    .bind(title_locales)
    .bind(description_locales)
    .bind(command.artwork_url.as_deref())
    .bind(command.sort_order)
    .bind(visibility)
    .bind(roles)
    .bind(operator_id as i64)
    .bind(organization_id as i64)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_sqlx)?;

    let shelf_id: i64 = row.try_get("id").map_err(map_sqlx)?;
    let uuid_value: String = row.try_get("uuid").map_err(map_sqlx)?;

    // Replace the member set: delete what the command no longer lists, then
    // upsert the rest in its own order.
    let keys: Vec<String> = command
        .members
        .iter()
        .map(|member| member.item_key.clone())
        .collect();
    if command.scope.as_str() == "plugin" && !keys.is_empty() {
        let own = sqlx::query_scalar::<_, String>(
            "SELECT plugin_key FROM ai_plugin
             WHERE tenant_id = $1 AND organization_id = $2
               AND plugin_key = ANY($3::text[]) AND deleted_at IS NULL",
        )
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(keys.as_slice())
        .fetch_all(&mut *tx)
        .await
        .map_err(map_sqlx)?;
        let foreign = sqlx::query_scalar::<_, String>(
            "SELECT DISTINCT plugin_key FROM ai_plugin
             WHERE tenant_id = $1 AND organization_id <> $2
               AND plugin_key = ANY($3::text[])",
        )
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(keys.as_slice())
        .fetch_all(&mut *tx)
        .await
        .map_err(map_sqlx)?;
        if let Some(leaked) = keys
            .iter()
            .find(|key| foreign.contains(key) && !own.contains(key))
        {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "featured member belongs to another organization's plugin catalog: {leaked}"
            )));
        }
    }
    sqlx::query(
        r#"
        DELETE FROM ai_featured_shelf_item
        WHERE featured_id = $1 AND tenant_id = $2 AND organization_id = $3
          AND item_key <> ALL($4::text[])
        "#,
    )
    .bind(shelf_id)
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(keys.as_slice())
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;

    for member in &command.members {
        sqlx::query(
            r#"
            INSERT INTO ai_featured_shelf_item (
                id, uuid, tenant_id, organization_id, featured_id, item_key, display_name,
                display_description, sort_order, install_with_collection, version, updated_by
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 1, $11)
            ON CONFLICT (tenant_id, organization_id, featured_id, item_key) DO UPDATE SET
                display_name = EXCLUDED.display_name,
                display_description = EXCLUDED.display_description,
                sort_order = EXCLUDED.sort_order,
                install_with_collection = EXCLUDED.install_with_collection,
                lifecycle_status = 1,
                deleted_at = NULL,
                version = ai_featured_shelf_item.version + 1,
                updated_at = CURRENT_TIMESTAMP,
                updated_by = EXCLUDED.updated_by
            "#,
        )
        .bind(new_plugins_snowflake_id(id_generator))
        .bind(new_plugins_uuid())
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(shelf_id)
        .bind(member.item_key.as_str())
        .bind(member.display_name.as_deref())
        .bind(member.display_description.as_deref())
        .bind(member.sort_order)
        .bind(member.install_with_collection)
        .bind(operator_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }

    tx.commit().await.map_err(map_sqlx)?;

    let title_locales: String = row.try_get("title_locales_json").map_err(map_sqlx)?;
    let description_locales: String = row.try_get("description_locales_json").map_err(map_sqlx)?;
    Ok(FeaturedShelfRecord {
        id: shelf_id.to_string(),
        uuid: uuid_value,
        shelf_code: row.try_get("shelf_code").map_err(map_sqlx)?,
        scope: row.try_get("scope").map_err(map_sqlx)?,
        kind: row.try_get("kind").map_err(map_sqlx)?,
        title: row.try_get("title").map_err(map_sqlx)?,
        description: row.try_get("description").map_err(map_sqlx)?,
        title_locales: json_from_text(&title_locales, "featured title locales")?,
        description_locales: json_from_text(&description_locales, "featured description locales")?,
        artwork_url: row.try_get("artwork_url").map_err(map_sqlx)?,
        sort_order: row.try_get("sort_order").map_err(map_sqlx)?,
        items: command
            .members
            .iter()
            .map(|member| FeaturedShelfItemRecord {
                item_key: member.item_key.clone(),
                sort_order: member.sort_order,
                install_with_collection: member.install_with_collection,
                display_name: member.display_name.clone(),
                display_description: member.display_description.clone(),
            })
            .collect(),
    })
}

/// Remove one shelf and its members in one transaction.
pub async fn delete_featured_shelf(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    scope: &str,
    shelf_code: &str,
) -> PluginsResult<()> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    sqlx::query(
        r#"
        DELETE FROM ai_featured_shelf_item
        WHERE tenant_id = $1 AND organization_id = $4
          AND featured_id IN (
            SELECT id FROM ai_featured_shelf
            WHERE tenant_id = $1 AND scope = $2 AND shelf_code = $3
              AND organization_id = $4
          )
        "#,
    )
    .bind(tenant_id as i64)
    .bind(scope)
    .bind(shelf_code)
    .bind(organization_id as i64)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    sqlx::query(
        "DELETE FROM ai_featured_shelf WHERE tenant_id = $1 AND scope = $2 AND shelf_code = $3 AND organization_id = $4",
    )
    .bind(tenant_id as i64)
    .bind(scope)
    .bind(shelf_code)
    .bind(organization_id as i64)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    tx.commit().await.map_err(map_sqlx)?;
    Ok(())
}

/// Curated shelves of one scope, projected with the governance columns the
/// consuming surface evaluates for the shelf itself.
///
/// The shared [`FeaturedShelfRecord`] carries curation only, so this projection
/// keeps the shelf's own visibility, organization scope, creator (the owner of
/// a `private` shelf) and role grants beside it. Admin reads use
/// [`list_featured_shelves`] and keep every shelf and member for editing.
async fn load_featured_shelves_with_access(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    scope: &str,
    include_tenant_global: bool,
) -> PluginsResult<Vec<FeaturedShelfAccessRecord>> {
    let shelf_rows = if include_tenant_global {
        sqlx::query(
            r#"
            SELECT id, uuid, shelf_code, scope, kind, title, description,
                   title_locales_json::text AS title_locales_json,
                   description_locales_json::text AS description_locales_json,
                   artwork_url, sort_order, visibility, organization_id,
                   created_by, allowed_role_codes_json::text AS allowed_role_codes_json
            FROM ai_featured_shelf
            WHERE tenant_id = $1 AND scope = $2
              AND (organization_id = $3
                   OR (organization_id = 0 AND $3::bigint <> 0
                       AND visibility IN ('tenant', 'public')
                       AND NOT EXISTS (
                           SELECT 1 FROM ai_featured_shelf own_shelf
                           WHERE own_shelf.tenant_id = ai_featured_shelf.tenant_id
                             AND own_shelf.scope = ai_featured_shelf.scope
                             AND own_shelf.organization_id = $3::bigint
                             AND own_shelf.shelf_code = ai_featured_shelf.shelf_code
                       )))
              AND lifecycle_status = 1
            ORDER BY sort_order ASC, shelf_code ASC
            "#,
        )
        .bind(tenant_id as i64)
        .bind(scope)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?
    } else {
        sqlx::query(
            r#"
            SELECT id, uuid, shelf_code, scope, kind, title, description,
                   title_locales_json::text AS title_locales_json,
                   description_locales_json::text AS description_locales_json,
                   artwork_url, sort_order, visibility, organization_id,
                   created_by, allowed_role_codes_json::text AS allowed_role_codes_json
            FROM ai_featured_shelf
            WHERE tenant_id = $1 AND scope = $2
              AND organization_id = $3 AND lifecycle_status = 1
            ORDER BY sort_order ASC, shelf_code ASC
            "#,
        )
        .bind(tenant_id as i64)
        .bind(scope)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?
    };

    if shelf_rows.is_empty() {
        return Ok(Vec::new());
    }

    // Curation only: member visibility is a surface decision. The app handler
    // drops members whose plugin is no longer catalog-visible; the admin
    // listing keeps them so an editor round-trip never loses a placement.
    let item_rows = if include_tenant_global {
        sqlx::query(
            r#"
            SELECT item.featured_id, item.item_key, item.sort_order,
                   item.install_with_collection, item.display_name, item.display_description
            FROM ai_featured_shelf_item AS item
            JOIN ai_featured_shelf AS shelf
              ON shelf.id = item.featured_id
             AND shelf.tenant_id = item.tenant_id
             AND shelf.organization_id = item.organization_id
            WHERE shelf.tenant_id = $1 AND shelf.scope = $2
              AND (shelf.organization_id = $3
                   OR (shelf.organization_id = 0 AND $3::bigint <> 0
                       AND shelf.visibility IN ('tenant', 'public')
                       AND NOT EXISTS (
                           SELECT 1 FROM ai_featured_shelf own_shelf
                           WHERE own_shelf.tenant_id = shelf.tenant_id
                             AND own_shelf.scope = shelf.scope
                             AND own_shelf.organization_id = $3::bigint
                             AND own_shelf.shelf_code = shelf.shelf_code
                       )))
              AND shelf.lifecycle_status = 1 AND item.lifecycle_status = 1
            ORDER BY item.sort_order ASC, item.item_key ASC
            "#,
        )
        .bind(tenant_id as i64)
        .bind(scope)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?
    } else {
        sqlx::query(
            r#"
            SELECT item.featured_id, item.item_key, item.sort_order,
                   item.install_with_collection, item.display_name, item.display_description
            FROM ai_featured_shelf_item AS item
            JOIN ai_featured_shelf AS shelf
              ON shelf.id = item.featured_id
             AND shelf.tenant_id = item.tenant_id
             AND shelf.organization_id = item.organization_id
            WHERE shelf.tenant_id = $1 AND shelf.scope = $2
              AND shelf.organization_id = $3
              AND shelf.lifecycle_status = 1 AND item.lifecycle_status = 1
            ORDER BY item.sort_order ASC, item.item_key ASC
            "#,
        )
        .bind(tenant_id as i64)
        .bind(scope)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?
    };

    let mut items_by_shelf: BTreeMap<i64, Vec<FeaturedShelfItemRecord>> = BTreeMap::new();
    for row in item_rows.iter() {
        let featured_id: i64 = row.try_get("featured_id").map_err(map_sqlx)?;
        items_by_shelf
            .entry(featured_id)
            .or_default()
            .push(FeaturedShelfItemRecord {
                item_key: row.try_get("item_key").map_err(map_sqlx)?,
                sort_order: row.try_get("sort_order").map_err(map_sqlx)?,
                install_with_collection: row
                    .try_get("install_with_collection")
                    .map_err(map_sqlx)?,
                display_name: row.try_get("display_name").map_err(map_sqlx)?,
                display_description: row.try_get("display_description").map_err(map_sqlx)?,
            });
    }

    let mut shelves = Vec::with_capacity(shelf_rows.len());
    for row in shelf_rows.iter() {
        let id: i64 = row.try_get("id").map_err(map_sqlx)?;
        let title_locales: String = row.try_get("title_locales_json").map_err(map_sqlx)?;
        let description_locales: String =
            row.try_get("description_locales_json").map_err(map_sqlx)?;
        let allowed_role_codes: String =
            row.try_get("allowed_role_codes_json").map_err(map_sqlx)?;
        let visibility: String = row.try_get("visibility").map_err(map_sqlx)?;
        let visibility = PluginVisibility::parse(&visibility).ok_or_else(|| {
            PluginsServiceError::Repository(format!(
                "invalid featured shelf visibility: {visibility}"
            ))
        })?;
        shelves.push(FeaturedShelfAccessRecord {
            shelf: FeaturedShelfRecord {
                id: id.to_string(),
                uuid: row.try_get("uuid").map_err(map_sqlx)?,
                shelf_code: row.try_get("shelf_code").map_err(map_sqlx)?,
                scope: row.try_get("scope").map_err(map_sqlx)?,
                kind: row.try_get("kind").map_err(map_sqlx)?,
                title: row.try_get("title").map_err(map_sqlx)?,
                description: row.try_get("description").map_err(map_sqlx)?,
                title_locales: json_from_text(&title_locales, "featured title locales")?,
                description_locales: json_from_text(
                    &description_locales,
                    "featured description locales",
                )?,
                artwork_url: row.try_get("artwork_url").map_err(map_sqlx)?,
                sort_order: row.try_get("sort_order").map_err(map_sqlx)?,
                items: items_by_shelf.remove(&id).unwrap_or_default(),
            },
            visibility,
            organization_id: row.try_get::<i64, _>("organization_id").map_err(map_sqlx)? as u64,
            owner_user_id: row.try_get::<i64, _>("created_by").map_err(map_sqlx)? as u64,
            allowed_role_codes: string_list_from_json(&allowed_role_codes, "featured shelf roles")?,
        });
    }
    Ok(shelves)
}

/// App catalog featured shelves: the caller's organization shelves plus the
/// verified tenant's tenant-global public shelves through the declared
/// base-data fallback. An organization shelf with the same code shadows the
/// tenant-global shelf. A TENANT login (`0`) reads only the tenant-global
/// bucket.
pub async fn list_featured_shelves_with_access(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    scope: &str,
) -> PluginsResult<Vec<FeaturedShelfAccessRecord>> {
    load_featured_shelves_with_access(pool, tenant_id, organization_id, scope, true).await
}

/// Curated shelves of one scope, each with its members in curation order.
///
/// Curation is its own model: the shelf rows carry the copy and the presentation
/// kind, the member rows carry the logical item keys. The store reads them in
/// two queries and groups the members by shelf, so a catalog renders a
/// collection without ever loading a record it did not ask for. This admin
/// curation read binds the resolved organization exactly; the app catalog's
/// declared tenant-global fallback lives in
/// [`list_featured_shelves_with_access`].
pub async fn list_featured_shelves(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    scope: &str,
) -> PluginsResult<Vec<FeaturedShelfRecord>> {
    Ok(
        load_featured_shelves_with_access(pool, tenant_id, organization_id, scope, false)
            .await?
            .into_iter()
            .map(|record| record.shelf)
            .collect(),
    )
}

/// Admin category page with store-side filtering and an exact filtered total.
pub async fn list_categories_page(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    filter: &CatalogViewFilter,
    keyword: Option<&str>,
    lifecycle_status: Option<PluginLifecycleStatus>,
    limit: i64,
    offset: i64,
) -> PluginsResult<(Vec<PluginCategoryRecord>, i64)> {
    let lifecycle_code = lifecycle_status.map(|status| status.as_db_code());
    let rows = sqlx::query(CATEGORY_PAGE_SQL_ADMIN)
        .bind(tenant_id as i64)
        .bind(keyword_pattern(keyword))
        .bind(filter.category_code())
        .bind(limit)
        .bind(offset)
        .bind(lifecycle_code)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = page(rows, row_to_category)?;
    if items.is_empty() && offset > 0 {
        total = sqlx::query(CATEGORY_PAGE_SQL_ADMIN)
            .bind(tenant_id as i64)
            .bind(keyword_pattern(keyword))
            .bind(filter.category_code())
            .bind(1_i64)
            .bind(0_i64)
            .bind(lifecycle_code)
            .bind(organization_id as i64)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?
            .and_then(|row| row.try_get::<i64, _>(LIST_TOTAL_SQL_COLUMN).ok())
            .unwrap_or(0);
    }
    Ok((items, total))
}

/// Catalog category page: the total counts only the visible, filtered rows.
pub async fn list_catalog_categories_page(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    filter: &CatalogViewFilter,
    keyword: Option<&str>,
    limit: i64,
    offset: i64,
) -> PluginsResult<(Vec<PluginCategoryRecord>, i64)> {
    let rows = sqlx::query(CATEGORY_PAGE_SQL_CATALOG)
        .bind(tenant_id as i64)
        .bind(keyword_pattern(keyword))
        .bind(filter.category_code())
        .bind(limit)
        .bind(offset)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (items, mut total) = page(rows, row_to_category)?;
    if items.is_empty() && offset > 0 {
        total = sqlx::query(CATEGORY_PAGE_SQL_CATALOG)
            .bind(tenant_id as i64)
            .bind(keyword_pattern(keyword))
            .bind(filter.category_code())
            .bind(1_i64)
            .bind(0_i64)
            .bind(organization_id as i64)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?
            .and_then(|row| row.try_get::<i64, _>(LIST_TOTAL_SQL_COLUMN).ok())
            .unwrap_or(0);
    }
    Ok((items, total))
}

pub async fn get_category(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    category_code: &str,
) -> PluginsResult<PluginCategoryRecord> {
    let query = format!(
        r#"
        SELECT {CATEGORY_SELECT}
        FROM ai_plugin_category
        WHERE tenant_id = $1 AND category_code = $2 AND organization_id = $3
          AND deleted_at IS NULL
        LIMIT 1
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(category_code)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    row.as_ref()
        .map(row_to_category)
        .transpose()?
        .ok_or_else(|| PluginsServiceError::NotFound(category_code.to_string()))
}

/// Inserts one category unless a live row already owns the code.
///
/// A soft-deleted row with the same `(tenant_id, category_code)` is revived
/// instead of colliding with the unique constraint, because deleting a
/// category leaves a tombstone the operator may legitimately want back.
pub async fn create_category(
    pool: &PgPool,
    id_generator: &SnowflakeIdGenerator,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    record: PluginCategoryRecord,
) -> PluginsResult<Option<PluginCategoryRecord>> {
    let id = resolve_entity_id(id_generator, record.id);
    let uuid = resolve_entity_uuid(&record.uuid);
    let tags_json = serde_json::to_value(&record.tags).map_err(|error| {
        PluginsServiceError::Repository(format!("encode tags_json failed: {error}"))
    })?;
    let attributes_json = serde_json::to_value(&record.attributes).map_err(|error| {
        PluginsServiceError::Repository(format!("encode attributes_json failed: {error}"))
    })?;
    let query = format!(
        r#"
        INSERT INTO ai_plugin_category (
            id, uuid, tenant_id, category_code, name, description, name_locales_json,
            description_locales_json, parent_id, sort_order, icon_ref, tags_json,
            attributes_json, lifecycle_status, version, created_by, updated_by, organization_id
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18
        )
        ON CONFLICT (tenant_id, organization_id, category_code) DO UPDATE SET
            name = EXCLUDED.name,
            description = EXCLUDED.description,
            name_locales_json = EXCLUDED.name_locales_json,
            description_locales_json = EXCLUDED.description_locales_json,
            parent_id = EXCLUDED.parent_id,
            sort_order = EXCLUDED.sort_order,
            icon_ref = EXCLUDED.icon_ref,
            tags_json = EXCLUDED.tags_json,
            attributes_json = EXCLUDED.attributes_json,
            lifecycle_status = EXCLUDED.lifecycle_status,
            version = ai_plugin_category.version + 1,
            updated_by = EXCLUDED.updated_by,
            updated_at = CURRENT_TIMESTAMP,
            deleted_at = NULL
        WHERE ai_plugin_category.deleted_at IS NOT NULL
        RETURNING {CATEGORY_SELECT}
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(id)
        .bind(uuid)
        .bind(tenant_id as i64)
        .bind(&record.category_code)
        .bind(&record.name)
        .bind(&record.description)
        .bind(record.name_locales.clone())
        .bind(record.description_locales.clone())
        .bind(record.parent_id)
        .bind(record.sort_order)
        .bind(&record.icon_ref)
        .bind(tags_json)
        .bind(attributes_json)
        .bind(record.lifecycle_status.as_db_code())
        .bind(record.version)
        .bind(operator_id as i64)
        .bind(operator_id as i64)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    let stored = row.as_ref().map(row_to_category).transpose()?;
    if stored.is_some() {
        // The resolved category gates the catalog, so a revive or create
        // moves the maintained total with it.
        refresh_catalog_state(pool, tenant_id).await;
    }
    Ok(stored)
}

/// Overwrites every writeable field of one live category.
pub async fn update_category(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    category_code: &str,
    record: PluginCategoryRecord,
) -> PluginsResult<PluginCategoryRecord> {
    let tags_json = serde_json::to_value(&record.tags).map_err(|error| {
        PluginsServiceError::Repository(format!("encode tags_json failed: {error}"))
    })?;
    let attributes_json = serde_json::to_value(&record.attributes).map_err(|error| {
        PluginsServiceError::Repository(format!("encode attributes_json failed: {error}"))
    })?;
    let query = format!(
        r#"
        UPDATE ai_plugin_category
        SET name = $3,
            description = $4,
            name_locales_json = $5,
            description_locales_json = $6,
            parent_id = $7,
            sort_order = $8,
            icon_ref = $9,
            tags_json = $10,
            attributes_json = $11,
            lifecycle_status = $12,
            version = version + 1,
            updated_by = $13,
            updated_at = CURRENT_TIMESTAMP
        WHERE tenant_id = $1 AND category_code = $2
          AND organization_id = $14 AND deleted_at IS NULL
        RETURNING {CATEGORY_SELECT}
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(category_code)
        .bind(&record.name)
        .bind(&record.description)
        .bind(record.name_locales.clone())
        .bind(record.description_locales.clone())
        .bind(record.parent_id)
        .bind(record.sort_order)
        .bind(&record.icon_ref)
        .bind(tags_json)
        .bind(attributes_json)
        .bind(record.lifecycle_status.as_db_code())
        .bind(operator_id as i64)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    let stored = row
        .as_ref()
        .map(row_to_category)
        .transpose()?
        .ok_or_else(|| PluginsServiceError::NotFound(category_code.to_string()))?;
    refresh_catalog_state(pool, tenant_id).await;
    Ok(stored)
}

/// Soft-deletes one live category and returns the tombstoned record.
pub async fn delete_category(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    category_code: &str,
) -> PluginsResult<PluginCategoryRecord> {
    let query = format!(
        r#"
        UPDATE ai_plugin_category
        SET lifecycle_status = 4,
            deleted_at = CURRENT_TIMESTAMP,
            version = version + 1,
            updated_by = $3,
            updated_at = CURRENT_TIMESTAMP
        WHERE tenant_id = $1 AND category_code = $2
          AND organization_id = $4 AND deleted_at IS NULL
        RETURNING {CATEGORY_SELECT}
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(category_code)
        .bind(operator_id as i64)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    let deleted = row
        .as_ref()
        .map(row_to_category)
        .transpose()?
        .ok_or_else(|| PluginsServiceError::NotFound(category_code.to_string()))?;
    refresh_catalog_state(pool, tenant_id).await;
    Ok(deleted)
}

/// Number of live managed plugins filed under one category code.
pub async fn count_plugins_in_category(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    category_code: &str,
) -> PluginsResult<i64> {
    let row = sqlx::query(
        r#"
        SELECT COUNT(*) AS plugin_count
        FROM ai_plugin
        WHERE tenant_id = $1 AND category_code = $2
          AND organization_id = $3
          AND deleted_at IS NULL AND lifecycle_status <> 4
        "#,
    )
    .bind(tenant_id as i64)
    .bind(category_code)
    .bind(organization_id as i64)
    .fetch_one(pool)
    .await
    .map_err(map_sqlx)?;
    row.try_get::<i64, _>("plugin_count").map_err(map_sqlx)
}

/// Rewrites one sibling group's order in one statement.
///
/// `orders` is the complete `(category_id, sort_order)` set the service already
/// computed, so the statement both renumbers and validates the set: a row that
/// no longer exists (or is deleted) leaves `rows_affected` short and the move
/// fails instead of persisting a partial order.
pub async fn apply_category_order(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    orders: &[(i64, i32)],
) -> PluginsResult<()> {
    if orders.is_empty() {
        return Ok(());
    }
    let ids = orders.iter().map(|(id, _)| *id).collect::<Vec<_>>();
    let sort_orders = orders.iter().map(|(_, order)| *order).collect::<Vec<_>>();
    let result = sqlx::query(
        r#"
        WITH ordered AS (
            SELECT *
            FROM unnest($2::bigint[], $3::integer[]) AS entries(category_id, sort_order)
        )
        UPDATE ai_plugin_category AS category
        SET sort_order = ordered.sort_order,
            version = category.version + 1,
            updated_by = $4,
            updated_at = CURRENT_TIMESTAMP
        FROM ordered
        WHERE category.tenant_id = $1
          AND category.organization_id = $5
          AND category.id = ordered.category_id
          AND category.deleted_at IS NULL
        "#,
    )
    .bind(tenant_id as i64)
    .bind(ids)
    .bind(sort_orders)
    .bind(operator_id as i64)
    .bind(organization_id as i64)
    .execute(pool)
    .await
    .map_err(map_sqlx)?;
    let expected = u64::try_from(orders.len()).unwrap_or(u64::MAX);
    if result.rows_affected() != expected {
        return Err(PluginsServiceError::NotFound(
            "one or more plugin categories no longer exist".to_string(),
        ));
    }
    Ok(())
}

pub async fn list_plugins(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
) -> PluginsResult<Vec<PluginRecord>> {
    let query = format!(
        r#"
        SELECT {PLUGIN_SELECT}
        FROM ai_plugin
        WHERE tenant_id = $1 AND organization_id = $2 AND {ACTIVE_ENTITY_FILTER}
        ORDER BY created_at DESC, id DESC
        "#
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let mut records = rows
        .iter()
        .map(row_to_plugin)
        .collect::<PluginsResult<Vec<_>>>()?;
    hydrate_plugin_children(pool, tenant_id, &mut records).await?;
    Ok(records)
}

/// Admin plugin page with store-side filtering and an exact filtered total.
pub async fn list_plugins_page(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    filter: &CatalogViewFilter,
    keyword: Option<&str>,
    lifecycle_status: Option<PluginLifecycleStatus>,
    limit: i64,
    offset: i64,
) -> PluginsResult<(Vec<PluginRecord>, i64)> {
    let lifecycle_code = lifecycle_status.map(|status| status.as_db_code());
    let rows = sqlx::query(PLUGIN_PAGE_SQL_ADMIN)
        .bind(tenant_id as i64)
        .bind(keyword_pattern(keyword))
        .bind(filter.category_code())
        .bind(filter.role_codes().to_vec())
        .bind(limit)
        .bind(offset)
        .bind(lifecycle_code)
        .bind(organization_id as i64)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (mut items, mut total) = page(rows, row_to_plugin)?;
    if items.is_empty() && offset > 0 {
        total = sqlx::query(PLUGIN_PAGE_SQL_ADMIN)
            .bind(tenant_id as i64)
            .bind(keyword_pattern(keyword))
            .bind(filter.category_code())
            .bind(filter.role_codes().to_vec())
            .bind(1_i64)
            .bind(0_i64)
            .bind(lifecycle_code)
            .bind(organization_id as i64)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?
            .and_then(|row| row.try_get::<i64, _>(LIST_TOTAL_SQL_COLUMN).ok())
            .unwrap_or(0);
    }
    hydrate_plugin_children(pool, tenant_id, &mut items).await?;
    Ok((items, total))
}

/// Public-market plugin page with hydrated child collections.
pub async fn list_public_plugins_page(
    pool: &PgPool,
    tenant_id: u64,
    filter: &CatalogViewFilter,
    keyword: Option<&str>,
    limit: i64,
    offset: i64,
) -> PluginsResult<(Vec<PluginRecord>, i64)> {
    let rows = sqlx::query(PLUGIN_PAGE_SQL_PUBLIC)
        .bind(tenant_id as i64)
        .bind(keyword_pattern(keyword))
        .bind(filter.category_code())
        .bind(filter.role_codes().to_vec())
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let (mut items, mut total) = page(rows, row_to_plugin)?;
    if items.is_empty() && offset > 0 {
        total = sqlx::query(PLUGIN_PAGE_SQL_PUBLIC)
            .bind(tenant_id as i64)
            .bind(keyword_pattern(keyword))
            .bind(filter.category_code())
            .bind(filter.role_codes().to_vec())
            .bind(1_i64)
            .bind(0_i64)
            .fetch_optional(pool)
            .await
            .map_err(map_sqlx)?
            .and_then(|row| row.try_get::<i64, _>(LIST_TOTAL_SQL_COLUMN).ok())
            .unwrap_or(0);
    }
    hydrate_plugin_children(pool, tenant_id, &mut items).await?;
    Ok((items, total))
}

/// One active public-market plugin by key with hydrated children. Private
/// rows and non-active rows collapse to `NotFound`.
pub async fn get_public_plugin(
    pool: &PgPool,
    tenant_id: u64,
    plugin_key: &str,
) -> PluginsResult<PluginRecord> {
    let query = format!(
        r#"
        SELECT {PLUGIN_SELECT}
        FROM ai_plugin
        WHERE tenant_id = $1 AND plugin_key = $2
          AND organization_id = 0 AND {CATALOG_VISIBLE_FILTER}
          AND visibility <> 'private'
        LIMIT 1
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(plugin_key)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    let Some(mut record) = row.as_ref().map(row_to_plugin).transpose()? else {
        return Err(PluginsServiceError::NotFound(plugin_key.to_string()));
    };
    hydrate_plugin_children(pool, tenant_id, std::slice::from_mut(&mut record)).await?;
    Ok(record)
}

/// Clones one active public-market plugin into `organization_id` in one
/// transaction: parent row, role grants, install targets, media and capability
/// disclosures are copied; the clone is organization-visible, unfeatured and
/// owned by the operator.
pub async fn import_public_plugin(
    pool: &PgPool,
    id_generator: &SnowflakeIdGenerator,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    plugin_key: &str,
) -> PluginsResult<PluginRecord> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let source_id: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM ai_plugin
         WHERE tenant_id = $1 AND plugin_key = $2 AND organization_id = 0
           AND deleted_at IS NULL AND lifecycle_status = 1 AND visibility <> 'private'
         LIMIT 1",
    )
    .bind(tenant_id as i64)
    .bind(plugin_key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let Some(source_id) = source_id else {
        return Err(PluginsServiceError::NotFound(plugin_key.to_string()));
    };
    let conflict = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(
             SELECT 1 FROM ai_plugin
             WHERE tenant_id = $1 AND organization_id = $2 AND plugin_key = $3
               AND deleted_at IS NULL
         )",
    )
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(plugin_key)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if conflict {
        return Err(PluginsServiceError::Conflict(format!(
            "plugin already exists in this organization: {plugin_key}"
        )));
    }
    let new_id = new_plugins_snowflake_id(id_generator);
    let insert_sql = r#"
        INSERT INTO ai_plugin (
            id, uuid, tenant_id, organization_id, owner_user_id, plugin_key, name, description,
            name_locales_json, description_locales_json, icon_url, usage_count, is_featured,
            featured_order, featured_title_locales_json, featured_description_locales_json,
            featured_image_url, category_id, category_code, version_label, provider,
            implementation_type, visibility, manifest_json, source_json,
            marketplace_metadata_json, install_status, lifecycle_status, tags_json,
            role_restricted, version, created_by, updated_by,
            catalog_provider, catalog_url, catalog_page_url, owner_login, npm_package,
            tarball_url, repository_url, repository_path, repository_ref, registry_version,
            added_on, stars_count, stars_checked_at, downloads_count, downloads_start,
            downloads_end, downloads_checked_at, is_deprecated, replaced_by_catalog_url,
            catalog_revision
        )
        SELECT
            $1, $2, tenant_id, $3, $4, plugin_key, name, description,
            name_locales_json, description_locales_json, icon_url, usage_count, FALSE,
            0, '{}'::jsonb, '{}'::jsonb, NULL, category_id, category_code, version_label,
            provider, implementation_type, 'organization', manifest_json, source_json,
            marketplace_metadata_json, install_status, 1, tags_json,
            role_restricted, 1, $4, $4,
            catalog_provider, catalog_url, catalog_page_url, owner_login, npm_package,
            tarball_url, repository_url, repository_path, repository_ref, registry_version,
            added_on, stars_count, stars_checked_at, downloads_count, downloads_start,
            downloads_end, downloads_checked_at, is_deprecated, replaced_by_catalog_url,
            catalog_revision
        FROM ai_plugin
        WHERE id = $5 AND tenant_id = $6 AND organization_id = 0
          AND deleted_at IS NULL AND lifecycle_status = 1 AND visibility <> 'private'
        "#;
    let inserted = sqlx::query(sqlx::AssertSqlSafe(insert_sql))
        .bind(new_id)
        .bind(new_plugins_uuid())
        .bind(organization_id as i64)
        .bind(operator_id as i64)
        .bind(source_id)
        .bind(tenant_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    if inserted.rows_affected() != 1 {
        return Err(PluginsServiceError::NotFound(plugin_key.to_string()));
    }
    sqlx::query(
        "INSERT INTO plugin_visibility_grant (tenant_id, organization_id, resource_id, role_code)
         SELECT tenant_id, $2, $1, role_code FROM plugin_visibility_grant
         WHERE tenant_id = $3 AND organization_id = 0 AND resource_id = $4
         ON CONFLICT (tenant_id, organization_id, resource_id, role_code) DO NOTHING",
    )
    .bind(new_id)
    .bind(organization_id as i64)
    .bind(tenant_id as i64)
    .bind(source_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let targets = sqlx::query(
        "SELECT target_kind, target_spec, package_name, package_version, is_default, source_priority, verified_at
         FROM ai_plugin_install_target
         WHERE tenant_id = $1 AND organization_id = 0 AND plugin_id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant_id as i64)
    .bind(source_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    for row in &targets {
        sqlx::query(
            "INSERT INTO ai_plugin_install_target (
                 id, uuid, tenant_id, organization_id, plugin_id, target_kind, target_spec,
                 package_name, package_version, is_default, source_priority, verified_at,
                 lifecycle_status, version, created_by, updated_by
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,1,1,$13,$13)",
        )
        .bind(new_plugins_snowflake_id(id_generator))
        .bind(new_plugins_uuid())
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(new_id)
        .bind(row.try_get::<String, _>("target_kind").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("target_spec").map_err(map_sqlx)?)
        .bind(
            row.try_get::<Option<String>, _>("package_name")
                .map_err(map_sqlx)?,
        )
        .bind(
            row.try_get::<Option<String>, _>("package_version")
                .map_err(map_sqlx)?,
        )
        .bind(row.try_get::<bool, _>("is_default").map_err(map_sqlx)?)
        .bind(row.try_get::<i32, _>("source_priority").map_err(map_sqlx)?)
        .bind(
            row.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("verified_at")
                .map_err(map_sqlx)?,
        )
        .bind(operator_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }
    let media = sqlx::query(
        "SELECT media_kind, url, sort_order, mime_type, width, height, source_url
         FROM ai_plugin_media
         WHERE tenant_id = $1 AND organization_id = 0 AND plugin_id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant_id as i64)
    .bind(source_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    for row in &media {
        sqlx::query(
            "INSERT INTO ai_plugin_media (
                 id, uuid, tenant_id, organization_id, plugin_id, media_kind, url, sort_order,
                 mime_type, width, height, source_url, lifecycle_status, version, created_by, updated_by
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,1,1,$13,$13)",
        )
        .bind(new_plugins_snowflake_id(id_generator))
        .bind(new_plugins_uuid())
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(new_id)
        .bind(row.try_get::<String, _>("media_kind").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("url").map_err(map_sqlx)?)
        .bind(row.try_get::<i32, _>("sort_order").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("mime_type").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<i32>, _>("width").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<i32>, _>("height").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("source_url").map_err(map_sqlx)?)
        .bind(operator_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }
    let capabilities = sqlx::query(
        "SELECT disclosure_kind, capability_code, checked_at, sort_order
         FROM ai_plugin_capability
         WHERE tenant_id = $1 AND organization_id = 0 AND plugin_id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant_id as i64)
    .bind(source_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    for row in &capabilities {
        sqlx::query(
            "INSERT INTO ai_plugin_capability (
                 id, uuid, tenant_id, organization_id, plugin_id, disclosure_kind,
                 capability_code, checked_at, sort_order, lifecycle_status, version,
                 created_by, updated_by
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,1,1,$10,$10)",
        )
        .bind(new_plugins_snowflake_id(id_generator))
        .bind(new_plugins_uuid())
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(new_id)
        .bind(
            row.try_get::<String, _>("disclosure_kind")
                .map_err(map_sqlx)?,
        )
        .bind(
            row.try_get::<String, _>("capability_code")
                .map_err(map_sqlx)?,
        )
        .bind(
            row.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("checked_at")
                .map_err(map_sqlx)?,
        )
        .bind(row.try_get::<i32, _>("sort_order").map_err(map_sqlx)?)
        .bind(operator_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }
    tx.commit().await.map_err(map_sqlx)?;
    refresh_catalog_state(pool, tenant_id).await;
    get_plugin(pool, tenant_id, organization_id, plugin_key).await
}

/// Publishes one active non-private plugin of `organization_id` to the
/// verified tenant's tenant-global public market (`organization_id = 0`) by
/// cloning the source row, its role grants, install targets, media and
/// capability disclosures in one transaction. The source row records the
/// derived clone id in `public_market_public_id`; the clone records its
/// source organization and plugin id so only that derived row can later be
/// unpublished.
pub async fn publish_public_plugin(
    pool: &PgPool,
    id_generator: &SnowflakeIdGenerator,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    plugin_key: &str,
) -> PluginsResult<PublicMarketPublicationRecord> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let source = sqlx::query(
        "SELECT id, lifecycle_status, visibility, public_market_public_id
         FROM ai_plugin
         WHERE tenant_id = $1 AND organization_id = $2 AND plugin_key = $3
           AND deleted_at IS NULL
         FOR UPDATE",
    )
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(plugin_key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let Some(source) = source else {
        return Err(PluginsServiceError::NotFound(plugin_key.to_string()));
    };
    let source_id = source.try_get::<i64, _>("id").map_err(map_sqlx)?;
    let lifecycle_status = source
        .try_get::<i16, _>("lifecycle_status")
        .map_err(map_sqlx)?;
    let visibility = source
        .try_get::<String, _>("visibility")
        .map_err(map_sqlx)?;
    let current_public_id = source
        .try_get::<i64, _>("public_market_public_id")
        .map_err(map_sqlx)?;
    if lifecycle_status != PluginLifecycleStatus::Active.as_db_code() {
        return Err(PluginsServiceError::InvalidArgument(format!(
            "plugin {plugin_key} must be active to publish to the public market"
        )));
    }
    if visibility == PluginVisibility::Private.as_str() {
        return Err(PluginsServiceError::InvalidArgument(format!(
            "private plugin {plugin_key} cannot be published to the public market"
        )));
    }
    if current_public_id != 0 {
        return Err(PluginsServiceError::Conflict(format!(
            "plugin {plugin_key} is already published to the public market"
        )));
    }
    let existing_public = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM ai_plugin
         WHERE tenant_id = $1 AND organization_id = 0 AND plugin_key = $2
         LIMIT 1",
    )
    .bind(tenant_id as i64)
    .bind(plugin_key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if existing_public.is_some() {
        return Err(PluginsServiceError::Conflict(format!(
            "a public market plugin already uses this key: {plugin_key}"
        )));
    }
    let new_id = new_plugins_snowflake_id(id_generator);
    let insert_sql = r#"
        INSERT INTO ai_plugin (
            id, uuid, tenant_id, organization_id, owner_user_id, plugin_key, name, description,
            name_locales_json, description_locales_json, icon_url, usage_count, is_featured,
            featured_order, featured_title_locales_json, featured_description_locales_json,
            featured_image_url, category_id, category_code, version_label, provider,
            implementation_type, visibility, manifest_json, source_json,
            marketplace_metadata_json, install_status, lifecycle_status, tags_json,
            role_restricted, version, created_by, updated_by,
            catalog_provider, catalog_url, catalog_page_url, owner_login, npm_package,
            tarball_url, repository_url, repository_path, repository_ref, registry_version,
            added_on, stars_count, stars_checked_at, downloads_count, downloads_start,
            downloads_end, downloads_checked_at, is_deprecated, replaced_by_catalog_url,
            catalog_revision, public_market_source_organization_id,
            public_market_source_plugin_id
        )
        SELECT
            $1, $2, tenant_id, 0, $3, plugin_key, name, description,
            name_locales_json, description_locales_json, icon_url, 0, FALSE,
            0, '{}'::jsonb, '{}'::jsonb, NULL, category_id, category_code, version_label,
            provider, implementation_type, 'public', manifest_json, source_json,
            marketplace_metadata_json, install_status, 1, tags_json,
            role_restricted, 1, $3, $3,
            catalog_provider, catalog_url, catalog_page_url, owner_login, npm_package,
            tarball_url, repository_url, repository_path, repository_ref, registry_version,
            added_on, stars_count, stars_checked_at, downloads_count, downloads_start,
            downloads_end, downloads_checked_at, is_deprecated, replaced_by_catalog_url,
            catalog_revision, $4, $5
        FROM ai_plugin
        WHERE id = $5 AND tenant_id = $6 AND organization_id = $4
          AND deleted_at IS NULL
        "#;
    let inserted = sqlx::query(sqlx::AssertSqlSafe(insert_sql))
        .bind(new_id)
        .bind(new_plugins_uuid())
        .bind(operator_id as i64)
        .bind(organization_id as i64)
        .bind(source_id)
        .bind(tenant_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    if inserted.rows_affected() != 1 {
        return Err(PluginsServiceError::Conflict(format!(
            "publishing plugin {plugin_key} changed concurrently"
        )));
    }
    sqlx::query(
        "INSERT INTO plugin_visibility_grant (tenant_id, organization_id, resource_id, role_code)
         SELECT tenant_id, 0, $1, role_code FROM plugin_visibility_grant
         WHERE tenant_id = $2 AND organization_id = $3 AND resource_id = $4
         ON CONFLICT (tenant_id, organization_id, resource_id, role_code) DO NOTHING",
    )
    .bind(new_id)
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(source_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let targets = sqlx::query(
        "SELECT target_kind, target_spec, package_name, package_version, is_default, source_priority, verified_at
         FROM ai_plugin_install_target
         WHERE tenant_id = $1 AND organization_id = $3 AND plugin_id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant_id as i64)
    .bind(source_id)
    .bind(organization_id as i64)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    for row in &targets {
        sqlx::query(
            "INSERT INTO ai_plugin_install_target (
                 id, uuid, tenant_id, organization_id, plugin_id, target_kind, target_spec,
                 package_name, package_version, is_default, source_priority, verified_at,
                 lifecycle_status, version, created_by, updated_by
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,1,1,$13,$13)",
        )
        .bind(new_plugins_snowflake_id(id_generator))
        .bind(new_plugins_uuid())
        .bind(tenant_id as i64)
        .bind(0_i64)
        .bind(new_id)
        .bind(row.try_get::<String, _>("target_kind").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("target_spec").map_err(map_sqlx)?)
        .bind(
            row.try_get::<Option<String>, _>("package_name")
                .map_err(map_sqlx)?,
        )
        .bind(
            row.try_get::<Option<String>, _>("package_version")
                .map_err(map_sqlx)?,
        )
        .bind(row.try_get::<bool, _>("is_default").map_err(map_sqlx)?)
        .bind(row.try_get::<i32, _>("source_priority").map_err(map_sqlx)?)
        .bind(
            row.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("verified_at")
                .map_err(map_sqlx)?,
        )
        .bind(operator_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }
    let media = sqlx::query(
        "SELECT media_kind, url, sort_order, mime_type, width, height, source_url
         FROM ai_plugin_media
         WHERE tenant_id = $1 AND organization_id = $3 AND plugin_id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant_id as i64)
    .bind(source_id)
    .bind(organization_id as i64)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    for row in &media {
        sqlx::query(
            "INSERT INTO ai_plugin_media (
                 id, uuid, tenant_id, organization_id, plugin_id, media_kind, url, sort_order,
                 mime_type, width, height, source_url, lifecycle_status, version, created_by, updated_by
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,1,1,$13,$13)",
        )
        .bind(new_plugins_snowflake_id(id_generator))
        .bind(new_plugins_uuid())
        .bind(tenant_id as i64)
        .bind(0_i64)
        .bind(new_id)
        .bind(row.try_get::<String, _>("media_kind").map_err(map_sqlx)?)
        .bind(row.try_get::<String, _>("url").map_err(map_sqlx)?)
        .bind(row.try_get::<i32, _>("sort_order").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<String>, _>("mime_type").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<i32>, _>("width").map_err(map_sqlx)?)
        .bind(row.try_get::<Option<i32>, _>("height").map_err(map_sqlx)?)
        .bind(
            row.try_get::<Option<String>, _>("source_url")
                .map_err(map_sqlx)?,
        )
        .bind(operator_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }
    let capabilities = sqlx::query(
        "SELECT disclosure_kind, capability_code, checked_at, sort_order
         FROM ai_plugin_capability
         WHERE tenant_id = $1 AND organization_id = $3 AND plugin_id = $2 AND deleted_at IS NULL",
    )
    .bind(tenant_id as i64)
    .bind(source_id)
    .bind(organization_id as i64)
    .fetch_all(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    for row in &capabilities {
        sqlx::query(
            "INSERT INTO ai_plugin_capability (
                 id, uuid, tenant_id, organization_id, plugin_id, disclosure_kind,
                 capability_code, checked_at, sort_order, lifecycle_status, version,
                 created_by, updated_by
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,1,1,$10,$10)",
        )
        .bind(new_plugins_snowflake_id(id_generator))
        .bind(new_plugins_uuid())
        .bind(tenant_id as i64)
        .bind(0_i64)
        .bind(new_id)
        .bind(
            row.try_get::<String, _>("disclosure_kind")
                .map_err(map_sqlx)?,
        )
        .bind(
            row.try_get::<String, _>("capability_code")
                .map_err(map_sqlx)?,
        )
        .bind(
            row.try_get::<Option<chrono::DateTime<chrono::Utc>>, _>("checked_at")
                .map_err(map_sqlx)?,
        )
        .bind(row.try_get::<i32, _>("sort_order").map_err(map_sqlx)?)
        .bind(operator_id as i64)
        .execute(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    }
    let updated = sqlx::query(
        "UPDATE ai_plugin
         SET public_market_public_id = $1, updated_by = $2, updated_at = CURRENT_TIMESTAMP
         WHERE tenant_id = $3 AND organization_id = $4 AND id = $5
           AND deleted_at IS NULL AND public_market_public_id = 0",
    )
    .bind(new_id)
    .bind(operator_id as i64)
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(source_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if updated.rows_affected() != 1 {
        return Err(PluginsServiceError::Conflict(format!(
            "publishing plugin {plugin_key} changed concurrently"
        )));
    }
    tx.commit().await.map_err(map_sqlx)?;
    refresh_catalog_state(pool, tenant_id).await;
    let source_id = u64::try_from(source_id)
        .map_err(|_| PluginsServiceError::Repository("source plugin id is negative".to_string()))?;
    let public_id = u64::try_from(new_id)
        .map_err(|_| PluginsServiceError::Repository("public plugin id is negative".to_string()))?;
    Ok(PublicMarketPublicationRecord {
        source_id,
        source_key: plugin_key.to_string(),
        public_id,
    })
}

/// Unpublishes one organization-owned plugin from the tenant-global public
/// market by hard-deleting only its derived public clone (with the clone's
/// child targets/media/capabilities and role grants) and clearing the source
/// row's publication link. The source row itself stays untouched.
pub async fn unpublish_public_plugin(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    plugin_key: &str,
) -> PluginsResult<()> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let source = sqlx::query(
        "SELECT id, public_market_public_id
         FROM ai_plugin
         WHERE tenant_id = $1 AND organization_id = $2 AND plugin_key = $3
           AND deleted_at IS NULL
         FOR UPDATE",
    )
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(plugin_key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let Some(source) = source else {
        return Err(PluginsServiceError::NotFound(plugin_key.to_string()));
    };
    let source_id = source.try_get::<i64, _>("id").map_err(map_sqlx)?;
    let public_id = source
        .try_get::<i64, _>("public_market_public_id")
        .map_err(map_sqlx)?;
    if public_id == 0 {
        return Err(PluginsServiceError::NotFound(format!(
            "plugin {plugin_key} is not published to the public market"
        )));
    }
    let derived = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM ai_plugin
         WHERE id = $1 AND tenant_id = $2 AND organization_id = 0
           AND public_market_source_organization_id = $3
           AND public_market_source_plugin_id = $4
         LIMIT 1",
    )
    .bind(public_id)
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(source_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if derived.is_none() {
        return Err(PluginsServiceError::NotFound(format!(
            "public market publication for plugin {plugin_key} was not found"
        )));
    }
    sqlx::query(
        "DELETE FROM plugin_visibility_grant
         WHERE tenant_id = $1 AND organization_id = 0 AND resource_id = $2",
    )
    .bind(tenant_id as i64)
    .bind(public_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    sqlx::query(
        "DELETE FROM ai_plugin_install_target
         WHERE tenant_id = $1 AND plugin_id = $2 AND organization_id = 0",
    )
    .bind(tenant_id as i64)
    .bind(public_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    sqlx::query(
        "DELETE FROM ai_plugin_media
         WHERE tenant_id = $1 AND plugin_id = $2 AND organization_id = 0",
    )
    .bind(tenant_id as i64)
    .bind(public_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    sqlx::query(
        "DELETE FROM ai_plugin_capability
         WHERE tenant_id = $1 AND plugin_id = $2 AND organization_id = 0",
    )
    .bind(tenant_id as i64)
    .bind(public_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let deleted = sqlx::query(
        "DELETE FROM ai_plugin
         WHERE id = $1 AND tenant_id = $2 AND organization_id = 0
           AND public_market_source_organization_id = $3
           AND public_market_source_plugin_id = $4",
    )
    .bind(public_id)
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(source_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if deleted.rows_affected() != 1 {
        return Err(PluginsServiceError::NotFound(format!(
            "public market publication for plugin {plugin_key} was not found"
        )));
    }
    let cleared = sqlx::query(
        "UPDATE ai_plugin
         SET public_market_public_id = 0
         WHERE tenant_id = $1 AND organization_id = $2 AND id = $3
           AND deleted_at IS NULL AND public_market_public_id = $4",
    )
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .bind(source_id)
    .bind(public_id)
    .execute(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    if cleared.rows_affected() != 1 {
        return Err(PluginsServiceError::Conflict(format!(
            "unpublishing plugin {plugin_key} changed concurrently"
        )));
    }
    tx.commit().await.map_err(map_sqlx)?;
    refresh_catalog_state(pool, tenant_id).await;
    Ok(())
}

/// Lists the organization's own non-deleted plugins that currently have an
/// active public-market publication.
pub async fn list_public_plugin_publications(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
) -> PluginsResult<Vec<PublicMarketPublicationRecord>> {
    let rows = sqlx::query(
        "SELECT id, plugin_key, public_market_public_id
         FROM ai_plugin
         WHERE tenant_id = $1 AND organization_id = $2 AND deleted_at IS NULL
           AND public_market_public_id <> 0
         ORDER BY plugin_key ASC",
    )
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .fetch_all(pool)
    .await
    .map_err(map_sqlx)?;
    let mut records = Vec::with_capacity(rows.len());
    for row in &rows {
        let source_id = row.try_get::<i64, _>("id").map_err(map_sqlx)?;
        let source_key = row.try_get::<String, _>("plugin_key").map_err(map_sqlx)?;
        let public_id = row
            .try_get::<i64, _>("public_market_public_id")
            .map_err(map_sqlx)?;
        records.push(PublicMarketPublicationRecord {
            source_id: u64::try_from(source_id).map_err(|_| {
                PluginsServiceError::Repository("source plugin id is negative".to_string())
            })?,
            source_key,
            public_id: u64::try_from(public_id).map_err(|_| {
                PluginsServiceError::Repository("public plugin id is negative".to_string())
            })?,
        });
    }
    Ok(records)
}

/// Admin plugin summary: counts over every non-deleted plugin matching the
/// same tenant/organization scope and filters as [`list_plugins_page`]. It
/// runs one aggregate query and never loads rows or a page window into memory.
pub async fn summarize_plugins(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    filter: &CatalogViewFilter,
    keyword: Option<&str>,
    lifecycle_status: Option<PluginLifecycleStatus>,
) -> PluginsResult<PluginSummary> {
    let lifecycle_code = lifecycle_status.map(|status| status.as_db_code());
    let row = sqlx::query(PLUGIN_SUMMARY_SQL_ADMIN)
        .bind(tenant_id as i64)
        .bind(keyword_pattern(keyword))
        .bind(filter.category_code())
        .bind(filter.role_codes().to_vec())
        .bind(lifecycle_code)
        .bind(organization_id as i64)
        .fetch_one(pool)
        .await
        .map_err(map_sqlx)?;
    Ok(PluginSummary {
        total: row.try_get("total").map_err(map_sqlx)?,
        active: row.try_get("active").map_err(map_sqlx)?,
        draft: row.try_get("draft").map_err(map_sqlx)?,
        featured: row.try_get("featured").map_err(map_sqlx)?,
    })
}

/// Catalog-visible plugins: only `active` rows inside the caller's visibility
/// scope, with featured placement and usage ordering.
///
/// Draft, disabled and archived plugins stay admin-only through
/// [`ACTIVE_ENTITY_FILTER`] on [`list_plugins`], and a plugin is listed only
/// when its visibility admits the caller: `tenant`/`public` for everyone,
/// `organization` for its own organization (`0` is the tenant-level sentinel)
/// and `private` for its owner.
pub async fn list_catalog_plugins(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    visibility: &VisibilityFilter,
) -> PluginsResult<Vec<PluginRecord>> {
    let scope = plugin_catalog_scope_predicate!("$2", "$3");
    let query = format!(
        r#"
        SELECT {PLUGIN_SELECT}
        FROM ai_plugin
        WHERE tenant_id = $1 AND {CATALOG_VISIBLE_FILTER}
          AND {scope}
          AND {policy}
          AND {category_active}
        ORDER BY updated_at DESC, plugin_key ASC
        "#,
        policy = plugin_policy_predicate!("$4", "$5"),
        category_active = plugin_category_active_predicate!()
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(user_id as i64)
        .bind(visibility.is_enabled())
        .bind(visibility.viewer().role_codes().to_vec())
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let mut records = rows
        .iter()
        .map(row_to_plugin)
        .collect::<PluginsResult<Vec<_>>>()?;
    hydrate_plugin_children(pool, tenant_id, &mut records).await?;
    Ok(records)
}

/// Catalog plugin page: the total counts only the visible, filtered rows.
///
/// The statement is chosen by shape and carries a static order, so the page
/// reads its rows through one index and takes its total from
/// [`catalog_page_total`] rather than from a window count over the same rows.
///
/// When the process snapshot is published and the request is exactly the
/// tenant-wide, newest-first, unfiltered catalog, the page is sliced out of the
/// snapshot instead and only the per-page child hydration reaches the database.
/// Every other shape keeps the statement below unchanged.
pub async fn list_catalog_plugins_page(
    pool: &PgPool,
    cache: Option<&CatalogCache<PluginCatalogSnapshot>>,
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
    if let Some(snapshot) = cache.and_then(|cache| cache.load()) {
        if let Some((mut items, total)) = page_from_snapshot(
            &snapshot,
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
        ) {
            hydrate_plugin_children(pool, tenant_id, &mut items).await?;
            return Ok((items, total));
        }
    }
    let rows = sqlx::query(catalog_page_sql(featured_only, sort))
        .bind(tenant_id as i64)
        .bind(organization_id as i64)
        .bind(user_id as i64)
        .bind(keyword_pattern(keyword))
        .bind(filter.category_code())
        .bind(visibility.is_enabled())
        .bind(visibility.viewer().role_codes().to_vec())
        .bind(limit)
        .bind(offset)
        .fetch_all(pool)
        .await
        .map_err(map_sqlx)?;
    let mut items = rows
        .iter()
        .map(row_to_plugin)
        .collect::<PluginsResult<Vec<_>>>()?;
    let total = catalog_page_total(
        pool,
        tenant_id,
        organization_id,
        user_id,
        filter,
        featured_only,
        keyword,
        visibility,
    )
    .await?;
    hydrate_plugin_children(pool, tenant_id, &mut items).await?;
    Ok((items, total))
}

pub async fn get_plugin(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    plugin_key: &str,
) -> PluginsResult<PluginRecord> {
    let query = format!(
        r#"
        SELECT {PLUGIN_SELECT}
        FROM ai_plugin
        WHERE tenant_id = $1 AND plugin_key = $2 AND organization_id = $3
          AND deleted_at IS NULL
        LIMIT 1
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(plugin_key)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    let Some(mut record) = row.as_ref().map(row_to_plugin).transpose()? else {
        return Err(PluginsServiceError::NotFound(plugin_key.to_string()));
    };
    hydrate_plugin_children(pool, tenant_id, std::slice::from_mut(&mut record)).await?;
    Ok(record)
}

/// Catalog plugin by key: the row must be `active` and inside the caller's
/// visibility scope, so a hidden plugin is indistinguishable from a missing
/// one on the marketplace surface.
pub async fn get_catalog_plugin(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    user_id: u64,
    plugin_key: &str,
    visibility: &VisibilityFilter,
) -> PluginsResult<Option<PluginRecord>> {
    let scope = plugin_catalog_scope_predicate!("$3", "$4");
    let query = format!(
        r#"
        SELECT {PLUGIN_SELECT}
        FROM ai_plugin
        WHERE tenant_id = $1 AND plugin_key = $2 AND {CATALOG_VISIBLE_FILTER}
          AND {scope}
          AND {policy}
          AND {category_active}
        ORDER BY (organization_id = $3::bigint) DESC, updated_at DESC, id DESC
        LIMIT 1
        "#,
        policy = plugin_policy_predicate!("$5", "$6"),
        category_active = plugin_category_active_predicate!()
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(plugin_key)
        .bind(organization_id as i64)
        .bind(user_id as i64)
        .bind(visibility.is_enabled())
        .bind(visibility.viewer().role_codes().to_vec())
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    let Some(mut record) = row.as_ref().map(row_to_plugin).transpose()? else {
        return Ok(None);
    };
    hydrate_plugin_children(pool, tenant_id, std::slice::from_mut(&mut record)).await?;
    Ok(Some(record))
}

/// The tenant's role-restriction switch for the plugin catalog.
pub async fn get_visibility_policy(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
) -> PluginsResult<VisibilityPolicyRecord> {
    let row = sqlx::query(
        "SELECT role_restriction_enabled, version, updated_at, updated_by
         FROM plugin_visibility_policy WHERE tenant_id = $1 AND organization_id = $2",
    )
    .bind(tenant_id as i64)
    .bind(organization_id as i64)
    .fetch_optional(pool)
    .await
    .map_err(map_sqlx)?;
    match row {
        Some(row) => Ok(VisibilityPolicyRecord {
            role_restriction_enabled: row.try_get("role_restriction_enabled").map_err(map_sqlx)?,
            version: row.try_get::<i64, _>("version").map_err(map_sqlx)? as u64,
            updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
            updated_by: row.try_get::<i64, _>("updated_by").map_err(map_sqlx)? as u64,
        }),
        None => Ok(VisibilityPolicyRecord {
            role_restriction_enabled: false,
            version: 1,
            updated_at: String::new(),
            updated_by: 0,
        }),
    }
}

/// Turns role restriction on or off with optimistic concurrency.
pub async fn update_visibility_policy(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    role_restriction_enabled: bool,
    expected_version: u64,
    updated_by: u64,
) -> PluginsResult<VisibilityPolicyRecord> {
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let tenant = tenant_id as i64;
    let organization = organization_id as i64;
    let existing = sqlx::query_scalar::<_, i64>(
        "SELECT version FROM plugin_visibility_policy
         WHERE tenant_id = $1 AND organization_id = $2 FOR UPDATE",
    )
    .bind(tenant)
    .bind(organization)
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_sqlx)?;

    match existing {
        None if expected_version > 1 => {
            return Err(PluginsServiceError::Conflict(
                "visibility policy was created concurrently".to_string(),
            ));
        }
        None => {
            let inserted = sqlx::query(
                "INSERT INTO plugin_visibility_policy
                     (tenant_id, organization_id, role_restriction_enabled, version, updated_at, updated_by)
                 VALUES ($1, $2, $3, 1, CURRENT_TIMESTAMP, $4)
                 ON CONFLICT (tenant_id, organization_id) DO NOTHING",
            )
            .bind(tenant)
            .bind(organization)
            .bind(role_restriction_enabled)
            .bind(updated_by as i64)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
            if inserted.rows_affected() != 1 {
                return Err(PluginsServiceError::Conflict(
                    "visibility policy was created concurrently".to_string(),
                ));
            }
        }
        Some(version) if version as u64 != expected_version => {
            return Err(PluginsServiceError::Conflict(
                "visibility policy version changed".to_string(),
            ));
        }
        Some(_) => {
            sqlx::query(
                "UPDATE plugin_visibility_policy
                 SET role_restriction_enabled = $3,
                     version = version + 1,
                     updated_at = CURRENT_TIMESTAMP,
                     updated_by = $4
                 WHERE tenant_id = $1 AND organization_id = $2",
            )
            .bind(tenant)
            .bind(organization)
            .bind(role_restriction_enabled)
            .bind(updated_by as i64)
            .execute(&mut *tx)
            .await
            .map_err(map_sqlx)?;
        }
    }

    let row = sqlx::query(
        "SELECT role_restriction_enabled, version, updated_at, updated_by
         FROM plugin_visibility_policy WHERE tenant_id = $1 AND organization_id = $2",
    )
    .bind(tenant)
    .bind(organization)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_sqlx)?;
    let record = VisibilityPolicyRecord {
        role_restriction_enabled: row.try_get("role_restriction_enabled").map_err(map_sqlx)?,
        version: row.try_get::<i64, _>("version").map_err(map_sqlx)? as u64,
        updated_at: timestamp_to_rfc3339(row.try_get("updated_at").map_err(map_sqlx)?),
        updated_by: row.try_get::<i64, _>("updated_by").map_err(map_sqlx)? as u64,
    };
    tx.commit().await.map_err(map_sqlx)?;
    Ok(record)
}

pub async fn create_plugin(
    pool: &PgPool,
    id_generator: &SnowflakeIdGenerator,
    tenant_id: u64,
    operator_id: u64,
    record: PluginRecord,
) -> PluginsResult<PluginRecord> {
    let id = resolve_entity_id(id_generator, record.id);
    let uuid = resolve_entity_uuid(&record.uuid);
    let tags_json = bind_string_list(&record.tags, "tags")?;
    let source_json = record
        .source
        .as_ref()
        .map(serde_json::to_value)
        .transpose()
        .map_err(|error| {
            PluginsServiceError::Repository(format!("encode source_json failed: {error}"))
        })?;
    let marketplace_metadata_json = record
        .marketplace_metadata
        .as_ref()
        .map(serde_json::to_value)
        .transpose()
        .map_err(|error| {
            PluginsServiceError::Repository(format!(
                "encode marketplace_metadata_json failed: {error}"
            ))
        })?;
    let query = format!(
        r#"
        INSERT INTO ai_plugin (
            id, uuid, tenant_id, organization_id, owner_user_id, plugin_key, name, description,
            name_locales_json, description_locales_json, icon_url, is_featured, featured_order,
            featured_title_locales_json, featured_description_locales_json, featured_image_url,
            category_id, category_code, version_label, provider, implementation_type, visibility,
            manifest_json, source_json, marketplace_metadata_json, install_status, lifecycle_status, tags_json,
            role_restricted, version, created_by, updated_by,
            catalog_provider, catalog_url, catalog_page_url, owner_login, npm_package, tarball_url,
            repository_url, repository_path, repository_ref, registry_version, added_on, stars_count,
            stars_checked_at, downloads_count, downloads_start, downloads_end, downloads_checked_at,
            is_deprecated, replaced_by_catalog_url, catalog_revision
        ) VALUES (
            $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18,
            $19, $20, $21, $22, $23, $24, $25, $26, $27, $28, $29, $30, $31, $32, $33, $34, $35,
            $36, $37, $38, $39, $40, $41, $42, $43, $44, $45, $46, $47, $48, $49, $50, $51, $52
        )
        RETURNING {PLUGIN_SELECT}
        "#
    );
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(id)
        .bind(uuid)
        .bind(tenant_id as i64)
        .bind(record.organization_id as i64)
        .bind(record.owner_user_id as i64)
        .bind(&record.plugin_key)
        .bind(&record.name)
        .bind(&record.description)
        .bind(record.name_locales.clone())
        .bind(record.description_locales.clone())
        .bind(&record.icon_url)
        .bind(record.featured)
        .bind(record.featured_order)
        .bind(record.featured_title_locales.clone())
        .bind(record.featured_description_locales.clone())
        .bind(&record.featured_image_url)
        .bind(record.category_id)
        .bind(&record.category_code)
        .bind(&record.version_label)
        .bind(&record.provider)
        .bind(record.implementation_type.as_str())
        .bind(record.visibility.as_str())
        .bind(record.manifest.clone())
        .bind(source_json)
        .bind(marketplace_metadata_json)
        .bind(record.install_status.as_str())
        .bind(record.lifecycle_status.as_db_code())
        .bind(tags_json)
        .bind(!record.allowed_role_codes.is_empty())
        .bind(record.version)
        .bind(operator_id as i64)
        .bind(operator_id as i64)
        // An admin-created plugin is not a catalog row: the catalog columns
        // keep their defaults and the child tables stay untouched.
        .bind(catalog_provider_value(&record).to_string())
        .bind(None::<String>)
        .bind(None::<String>)
        .bind(None::<String>)
        .bind(None::<String>)
        .bind(None::<String>)
        .bind(None::<String>)
        .bind(None::<String>)
        .bind(None::<String>)
        .bind(None::<String>)
        .bind(None::<chrono::NaiveDate>)
        .bind(0_i64)
        .bind(None::<chrono::DateTime<chrono::Utc>>)
        .bind(0_i64)
        .bind(None::<chrono::NaiveDate>)
        .bind(None::<chrono::NaiveDate>)
        .bind(None::<chrono::DateTime<chrono::Utc>>)
        .bind(false)
        .bind(None::<String>)
        .bind(None::<String>)
        .fetch_one(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    let created = row_to_plugin(&row)?;
    replace_visibility_grants(
        &mut tx,
        tenant_id,
        created.organization_id,
        created.id,
        &record.allowed_role_codes,
    )
    .await?;
    tx.commit().await.map_err(map_sqlx)?;
    refresh_catalog_state(pool, tenant_id).await;
    get_plugin(
        pool,
        tenant_id,
        created.organization_id,
        &created.plugin_key,
    )
    .await
}

pub async fn update_plugin(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    plugin_key: &str,
    record: PluginRecord,
) -> PluginsResult<PluginRecord> {
    let tags_json = bind_string_list(&record.tags, "tags")?;
    let source_json = record
        .source
        .as_ref()
        .map(serde_json::to_value)
        .transpose()
        .map_err(|error| {
            PluginsServiceError::Repository(format!("encode source_json failed: {error}"))
        })?;
    let marketplace_metadata_json = record
        .marketplace_metadata
        .as_ref()
        .map(serde_json::to_value)
        .transpose()
        .map_err(|error| {
            PluginsServiceError::Repository(format!(
                "encode marketplace_metadata_json failed: {error}"
            ))
        })?;
    let query = format!(
        r#"
        UPDATE ai_plugin SET
            name = $3,
            description = $4,
            name_locales_json = $5,
            description_locales_json = $6,
            icon_url = $7,
            is_featured = $8,
            featured_order = $9,
            featured_title_locales_json = $10,
            featured_description_locales_json = $11,
            featured_image_url = $12,
            category_id = $13,
            category_code = $14,
            version_label = $15,
            provider = $16,
            implementation_type = $17,
            visibility = $18,
            manifest_json = $19,
            source_json = $20,
            marketplace_metadata_json = $21,
            install_status = $22,
            lifecycle_status = $23,
            tags_json = $24,
            role_restricted = $25,
            organization_id = $26,
            owner_user_id = $27,
            version = ai_plugin.version + 1,
            updated_by = $28,
            catalog_provider = $29,
            catalog_url = $30,
            catalog_page_url = $31,
            owner_login = $32,
            npm_package = $33,
            tarball_url = $34,
            repository_url = $35,
            repository_path = $36,
            repository_ref = $37,
            registry_version = $38,
            added_on = $39,
            stars_count = $40,
            stars_checked_at = $41,
            downloads_count = $42,
            downloads_start = $43,
            downloads_end = $44,
            downloads_checked_at = $45,
            is_deprecated = $46,
            replaced_by_catalog_url = $47,
            catalog_revision = $48,
            updated_at = CURRENT_TIMESTAMP
        WHERE tenant_id = $1 AND plugin_key = $2 AND organization_id = $49
          AND deleted_at IS NULL
        RETURNING {PLUGIN_SELECT}
        "#
    );
    let mut tx = pool.begin().await.map_err(map_sqlx)?;
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(plugin_key)
        .bind(&record.name)
        .bind(&record.description)
        .bind(record.name_locales.clone())
        .bind(record.description_locales.clone())
        .bind(&record.icon_url)
        .bind(record.featured)
        .bind(record.featured_order)
        .bind(record.featured_title_locales.clone())
        .bind(record.featured_description_locales.clone())
        .bind(&record.featured_image_url)
        .bind(record.category_id)
        .bind(&record.category_code)
        .bind(&record.version_label)
        .bind(&record.provider)
        .bind(record.implementation_type.as_str())
        .bind(record.visibility.as_str())
        .bind(record.manifest.clone())
        .bind(source_json)
        .bind(marketplace_metadata_json)
        .bind(record.install_status.as_str())
        .bind(record.lifecycle_status.as_db_code())
        .bind(tags_json)
        .bind(!record.allowed_role_codes.is_empty())
        .bind(record.organization_id as i64)
        .bind(record.owner_user_id as i64)
        .bind(operator_id as i64)
        // The record carries the stored catalog facts, so an admin edit
        // rewrites them unchanged; a record built without them falls back to
        // the column default/NULL instead of clearing a catalog row silently.
        .bind(catalog_provider_value(&record).to_string())
        .bind(&record.catalog_url)
        .bind(&record.catalog_page_url)
        .bind(&record.owner_login)
        .bind(&record.npm_package)
        .bind(&record.tarball_url)
        .bind(&record.repository_url)
        .bind(&record.repository_path)
        .bind(&record.repository_ref)
        .bind(&record.registry_version)
        .bind(parse_date(record.added_on.as_ref(), "addedOn")?)
        .bind(i64::try_from(record.stars_count).unwrap_or(i64::MAX))
        .bind(parse_timestamp(
            record.stars_checked_at.as_ref(),
            "starsCheckedAt",
        )?)
        .bind(i64::try_from(record.downloads_count).unwrap_or(i64::MAX))
        .bind(parse_date(
            record.downloads_start.as_ref(),
            "downloadsStart",
        )?)
        .bind(parse_date(record.downloads_end.as_ref(), "downloadsEnd")?)
        .bind(parse_timestamp(
            record.downloads_checked_at.as_ref(),
            "downloadsCheckedAt",
        )?)
        .bind(record.is_deprecated)
        .bind(&record.replaced_by_catalog_url)
        .bind(&record.catalog_revision)
        .bind(organization_id as i64)
        .fetch_optional(&mut *tx)
        .await
        .map_err(map_sqlx)?;
    let Some(updated) = row.as_ref().map(row_to_plugin).transpose()? else {
        return Err(PluginsServiceError::NotFound(plugin_key.to_string()));
    };
    replace_visibility_grants(
        &mut tx,
        tenant_id,
        updated.organization_id,
        updated.id,
        &record.allowed_role_codes,
    )
    .await?;
    tx.commit().await.map_err(map_sqlx)?;
    refresh_catalog_state(pool, tenant_id).await;
    get_plugin(pool, tenant_id, organization_id, plugin_key).await
}

/// Tenant-wide bulk plugin status flip in one statement, then one catalog
/// state refresh (the maintained total and snapshot generation move with
/// the flip, exactly like a per-row update).
pub async fn set_plugins_status(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    source_status: PluginLifecycleStatus,
    target_status: PluginLifecycleStatus,
    category_code: Option<&str>,
) -> PluginsResult<u64> {
    let narrowed = category_code
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_lowercase);
    let result = sqlx::query(PLUGIN_SET_STATUS_SQL)
        .bind(tenant_id as i64)
        .bind(source_status.as_db_code())
        .bind(target_status.as_db_code())
        .bind(narrowed)
        .bind(operator_id as i64)
        .bind(organization_id as i64)
        .execute(pool)
        .await
        .map_err(map_sqlx)?;
    refresh_catalog_state(pool, tenant_id).await;
    Ok(result.rows_affected())
}

/// Tenant-wide bulk category status flip in one statement. Category rows
/// gate the catalog page and the snapshot fill, so the catalog state refresh
/// shares the flip exactly like a per-row category write.
pub async fn set_categories_status(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    operator_id: u64,
    source_status: PluginLifecycleStatus,
    target_status: PluginLifecycleStatus,
) -> PluginsResult<u64> {
    let result = sqlx::query(CATEGORY_SET_STATUS_SQL)
        .bind(tenant_id as i64)
        .bind(source_status.as_db_code())
        .bind(target_status.as_db_code())
        .bind(operator_id as i64)
        .bind(organization_id as i64)
        .execute(pool)
        .await
        .map_err(map_sqlx)?;
    refresh_catalog_state(pool, tenant_id).await;
    Ok(result.rows_affected())
}

/// Replaces every role grant of one plugin inside the caller's transaction so
/// the parent row and its role grants commit or roll back together.
async fn replace_visibility_grants(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    tenant_id: u64,
    organization_id: u64,
    plugin_id: i64,
    role_codes: &[String],
) -> PluginsResult<()> {
    let tenant = tenant_id as i64;
    let organization = organization_id as i64;
    let resource = plugin_id;
    let grants = normalize_allowed_role_codes(role_codes);
    sqlx::query(
        "DELETE FROM plugin_visibility_grant
         WHERE tenant_id = $1 AND organization_id = $2 AND resource_id = $3",
    )
    .bind(tenant)
    .bind(organization)
    .bind(resource)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx)?;
    if !grants.is_empty() {
        sqlx::query(
            "INSERT INTO plugin_visibility_grant (tenant_id, organization_id, resource_id, role_code)
             SELECT $1, $2, $3, UNNEST($4::text[])",
        )
        .bind(tenant)
        .bind(organization)
        .bind(resource)
        .bind(&grants)
        .execute(&mut **tx)
        .await
        .map_err(map_sqlx)?;
    }
    sqlx::query(
        "UPDATE ai_plugin SET role_restricted = $4
         WHERE tenant_id = $1 AND organization_id = $2 AND id = $3",
    )
    .bind(tenant)
    .bind(organization)
    .bind(resource)
    .bind(!grants.is_empty())
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx)?;
    Ok(())
}

pub async fn delete_plugin(
    pool: &PgPool,
    tenant_id: u64,
    organization_id: u64,
    plugin_key: &str,
) -> PluginsResult<PluginRecord> {
    let query = format!(
        r#"
        UPDATE ai_plugin
        SET lifecycle_status = 4, deleted_at = CURRENT_TIMESTAMP, updated_at = CURRENT_TIMESTAMP
        WHERE tenant_id = $1 AND plugin_key = $2 AND organization_id = $3
          AND deleted_at IS NULL
        RETURNING {PLUGIN_SELECT}
        "#
    );
    let row = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .bind(plugin_key)
        .bind(organization_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(map_sqlx)?;
    let deleted = row
        .as_ref()
        .map(row_to_plugin)
        .transpose()?
        .ok_or_else(|| PluginsServiceError::NotFound(plugin_key.to_string()))?;
    refresh_catalog_state(pool, tenant_id).await;
    Ok(deleted)
}

fn bind_string_list(items: &[String], field: &str) -> PluginsResult<serde_json::Value> {
    let encoded = string_list_to_json(items, field)?;
    serde_json::from_str(&encoded).map_err(|error| {
        PluginsServiceError::Repository(format!("encode {field} json failed: {error}"))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every catalog page shape the repository can emit, newest first.
    const CATALOG_PAGE_STATEMENTS: [&str; 3] = [
        PLUGIN_CATALOG_PAGE_SQL_NEWEST,
        PLUGIN_CATALOG_PAGE_SQL_USAGE,
        PLUGIN_CATALOG_PAGE_SQL_FEATURED,
    ];

    #[test]
    fn paged_queries_select_through_the_documented_visibility_filter() {
        assert!(PLUGIN_PAGE_SQL_ADMIN.contains(ACTIVE_ENTITY_FILTER));
        assert!(CATEGORY_PAGE_SQL_ADMIN.contains(ACTIVE_ENTITY_FILTER));
        assert!(CATEGORY_PAGE_SQL_CATALOG.contains(CATALOG_VISIBLE_FILTER));

        // A copy-paste swap would list admin-only rows (or hide live ones).
        assert!(!PLUGIN_PAGE_SQL_ADMIN.contains(CATALOG_VISIBLE_FILTER));
        assert!(!CATEGORY_PAGE_SQL_ADMIN.contains(CATALOG_VISIBLE_FILTER));
        assert!(!CATEGORY_PAGE_SQL_CATALOG.contains(ACTIVE_ENTITY_FILTER));
        for sql in CATALOG_PAGE_STATEMENTS {
            assert!(sql.contains(CATALOG_VISIBLE_FILTER));
            assert!(!sql.contains(ACTIVE_ENTITY_FILTER));
        }
    }

    /// The summary is one aggregate statement over the same filtered set the
    /// admin list cuts its page from. It must keep the resolved organization
    /// scope, every list filter, the soft-delete exclusion and no visibility
    /// widening or pagination window.
    #[test]
    fn admin_summary_shares_the_list_filters_and_counts_every_matching_row() {
        let sql = PLUGIN_SUMMARY_SQL_ADMIN;
        assert!(sql.contains("COUNT(*) AS total"));
        assert!(sql.contains("COUNT(*) FILTER (WHERE lifecycle_status = 1) AS active"));
        assert!(sql.contains("COUNT(*) FILTER (WHERE lifecycle_status = 0) AS draft"));
        assert!(sql.contains("COUNT(*) FILTER (WHERE is_featured) AS featured"));
        assert!(sql.contains(ACTIVE_ENTITY_FILTER));
        assert!(!sql.contains(CATALOG_VISIBLE_FILTER));
        assert!(sql.contains("tenant_id = $1"));
        assert!(sql.contains("organization_id = $6"));
        assert!(sql.contains(plugin_keyword_predicate!("$2")));
        assert!(sql.contains(category_code_predicate!("$3")));
        assert!(sql.contains(plugin_role_predicate!("$4")));
        assert!(sql.contains("($5::smallint IS NULL OR lifecycle_status = $5)"));
        assert!(!sql.contains("visibility IN"));
        assert!(!sql.contains("LIMIT"));
        assert!(!sql.contains("OFFSET"));
        assert!(!sql.contains("::bigint"));
        assert!(sql.ends_with(admin_plugin_filter_predicates!(
            "$1", "$2", "$3", "$4", "$5", "$6"
        )));
        assert!(PLUGIN_PAGE_SQL_ADMIN.ends_with(&format!(
            "{} ORDER BY created_at DESC, id DESC LIMIT $5 OFFSET $6",
            admin_plugin_filter_predicates!("$1", "$2", "$3", "$4", "$7", "$8")
        )));
    }

    #[test]
    fn admin_and_category_pages_count_and_window_in_one_statement() {
        let admin_plugin_sql = PLUGIN_PAGE_SQL_ADMIN;
        assert!(admin_plugin_sql.contains("COUNT(*) OVER()"));
        assert!(admin_plugin_sql.contains(LIST_TOTAL_SQL_COLUMN));
        assert!(admin_plugin_sql.contains("LIMIT $5 OFFSET $6"));
        assert!(admin_plugin_sql.contains(plugin_keyword_predicate!("$2")));
        assert!(admin_plugin_sql.contains(category_code_predicate!("$3")));
        assert!(admin_plugin_sql.contains(plugin_role_predicate!("$4")));
        assert!(admin_plugin_sql.contains("($7::smallint IS NULL OR lifecycle_status = $7)"));

        for sql in [CATEGORY_PAGE_SQL_ADMIN, CATEGORY_PAGE_SQL_CATALOG] {
            assert!(sql.contains("COUNT(*) OVER()"));
            assert!(sql.contains(LIST_TOTAL_SQL_COLUMN));
            assert!(sql.contains("LIMIT $4 OFFSET $5"));
            assert!(sql.contains(category_keyword_predicate!("$2")));
            assert!(sql.contains(category_code_predicate!("$3")));
            // Categories carry no role list, so no role predicate is applied.
            assert!(!sql.contains("allowed_role_codes_json"));
        }
        assert!(CATEGORY_PAGE_SQL_ADMIN.contains("($6::smallint IS NULL OR lifecycle_status = $6)"));
        assert!(!CATEGORY_PAGE_SQL_CATALOG.contains("::smallint IS NULL"));
    }

    /// Admin defaults are newest-first by creation with the id as a stable
    /// tie-break. An explicit category `sort_order` keeps its configured order
    /// and only ties fall back to newest-first; catalog page orders are not
    /// part of this admin default and stay unchanged.
    #[test]
    fn admin_default_orders_are_newest_first_and_preserve_configured_order() {
        assert!(PLUGIN_PAGE_SQL_ADMIN
            .ends_with(" ORDER BY created_at DESC, id DESC LIMIT $5 OFFSET $6"));
        assert!(CATEGORY_PAGE_SQL_ADMIN
            .ends_with(" ORDER BY sort_order ASC, created_at DESC, id DESC LIMIT $4 OFFSET $5"));
        assert!(CATEGORY_PAGE_SQL_CATALOG
            .ends_with(" ORDER BY sort_order ASC, category_code ASC LIMIT $4 OFFSET $5"));
        for sql in CATALOG_PAGE_STATEMENTS {
            assert!(!sql.contains("ORDER BY created_at DESC, id DESC"));
        }
        assert!(PLUGIN_CATALOG_PAGE_SQL_NEWEST
            .ends_with(" ORDER BY updated_at DESC, plugin_key ASC LIMIT $8 OFFSET $9"));
    }

    /// The bulk enable/disable commands must stay single statements keyed on
    /// tenant + source status, so "close all" never degrades into one update
    /// per row and a repeated call is a no-op.
    #[test]
    fn bulk_status_statements_flip_one_source_status_in_one_statement() {
        for sql in [PLUGIN_SET_STATUS_SQL, CATEGORY_SET_STATUS_SQL] {
            assert_eq!(
                sql.matches("UPDATE ai_plugin").count(),
                1,
                "the bulk flip must be one statement"
            );
            assert!(sql.contains("tenant_id = $1"));
            assert!(sql.contains("deleted_at IS NULL"));
            assert!(sql.contains("lifecycle_status = $2"));
            assert!(sql.contains("lifecycle_status = $3"));
            assert!(sql.contains("version = version + 1"));
        }
        assert!(PLUGIN_SET_STATUS_SQL.contains("LOWER(category_code) = $4"));
        assert!(
            !CATEGORY_SET_STATUS_SQL.contains("tenant_id IN (0, $1)"),
            "bulk category flips must never move shared platform rows"
        );
        // Every catalog page shape carries the resolved-category gate.
        for sql in CATALOG_PAGE_STATEMENTS {
            assert!(sql.contains(plugin_category_active_predicate!()));
        }
    }

    #[test]
    fn catalog_pages_keep_their_predicates_and_use_static_orders() {
        let where_clause = catalog_page_where!();
        for sql in CATALOG_PAGE_STATEMENTS {
            // The predicates are shared by every shape and by the count
            // fallback, so a page can never count a different set than it cuts.
            assert!(sql.contains(where_clause));
            assert!(sql.contains(plugin_keyword_predicate!("$4")));
            assert!(sql.contains("LOWER(name_locales_json::text) LIKE $4"));
            assert!(sql.contains("LOWER(description_locales_json::text) LIKE $4"));
            assert!(sql.contains(category_code_predicate!("$5")));
            assert!(sql.contains(plugin_policy_predicate!("$6", "$7")));
            assert!(sql.contains("$6::boolean = FALSE"));
            // A parameterised (or NULLS LAST) order cannot be served by the
            // index and brings back the top-N sort this shape avoids.
            assert!(!sql.contains("CASE WHEN"));
            assert!(!sql.contains("NULLS LAST"));
            // The total comes from the state row, not from a window count.
            assert!(!sql.contains("COUNT(*) OVER()"));
            assert!(!sql.contains(LIST_TOTAL_SQL_COLUMN));
            assert!(sql.ends_with("LIMIT $8 OFFSET $9"));
        }

        assert!(PLUGIN_CATALOG_PAGE_SQL_NEWEST
            .ends_with(" ORDER BY updated_at DESC, plugin_key ASC LIMIT $8 OFFSET $9"));
        assert!(PLUGIN_CATALOG_PAGE_SQL_USAGE.ends_with(
            " ORDER BY usage_count DESC, updated_at DESC, plugin_key ASC LIMIT $8 OFFSET $9"
        ));
        assert!(PLUGIN_CATALOG_PAGE_SQL_FEATURED.ends_with(
            " AND is_featured ORDER BY featured_order ASC, plugin_key ASC LIMIT $8 OFFSET $9"
        ));
    }

    #[test]
    fn catalog_page_statements_are_chosen_by_shape() {
        assert_eq!(
            catalog_page_sql(false, PluginCatalogSort::UpdatedAtDesc),
            PLUGIN_CATALOG_PAGE_SQL_NEWEST
        );
        assert_eq!(
            catalog_page_sql(false, PluginCatalogSort::UsageCountDesc),
            PLUGIN_CATALOG_PAGE_SQL_USAGE
        );
        // The featured shelf keeps its placement order for either requested
        // sort, exactly as the former CASE order did.
        assert_eq!(
            catalog_page_sql(true, PluginCatalogSort::UpdatedAtDesc),
            PLUGIN_CATALOG_PAGE_SQL_FEATURED
        );
        assert_eq!(
            catalog_page_sql(true, PluginCatalogSort::UsageCountDesc),
            PLUGIN_CATALOG_PAGE_SQL_FEATURED
        );
    }

    #[test]
    fn catalog_snapshot_eligibility_keeps_only_the_unfiltered_shape() {
        use sdkwork_utils_rust::data_visibility::{VisibilityPolicy, VisibilityViewer};

        let viewer = || VisibilityViewer::new(Vec::new());
        let open = VisibilityFilter::new(&VisibilityPolicy::all_roles(), viewer());
        let restricted = VisibilityFilter::new(
            &VisibilityPolicy {
                role_restriction_enabled: true,
                version: 1,
            },
            viewer(),
        );
        let all_data = CatalogViewFilter::all_data();
        let one_category = CatalogViewFilter::from_query(Some("code-development"), None);

        // The plain tenant-wide catalog is the one shape the snapshot holds.
        assert!(!catalog_page_is_narrowed(None, &all_data, false, &open));
        // Each remaining predicate selects a set the snapshot does not hold.
        assert!(catalog_page_is_narrowed(
            Some("catalog"),
            &all_data,
            false,
            &open
        ));
        assert!(catalog_page_is_narrowed(None, &one_category, false, &open));
        assert!(catalog_page_is_narrowed(None, &all_data, true, &open));
        assert!(catalog_page_is_narrowed(
            None,
            &all_data,
            false,
            &restricted
        ));
        assert!(catalog_page_is_narrowed(
            Some("catalog"),
            &one_category,
            true,
            &restricted
        ));
        // A blank keyword is the unfiltered view, exactly like `None`.
        assert!(!catalog_page_is_narrowed(
            Some("  "),
            &all_data,
            false,
            &open
        ));
    }

    #[test]
    fn catalog_state_row_is_refreshed_by_one_statement_and_totals_reuse_the_page_predicates() {
        assert!(CATALOG_STATE_REFRESH_SQL.contains(CATALOG_VISIBLE_FILTER));
        assert!(CATALOG_STATE_REFRESH_SQL.contains(plugin_category_active_predicate!()));
        assert!(CATALOG_STATE_REFRESH_SQL.contains("ON CONFLICT (tenant_id) DO UPDATE"));
        assert!(CATALOG_STATE_REFRESH_SQL.contains("revision = plugin_catalog_state.revision + 1"));
        assert!(CATALOG_STATE_REFRESH_SQL.contains("item_count = EXCLUDED.item_count"));

        for sql in [PLUGIN_CATALOG_COUNT_SQL, PLUGIN_CATALOG_COUNT_FEATURED_SQL] {
            assert!(sql.contains("SELECT COUNT(*) AS __catalog_total"));
            assert!(sql.contains(catalog_page_where!()));
            assert!(sql.contains(plugin_category_active_predicate!()));
            // The only ORDER BY allowed is the resolved-category subquery's.
            assert!(!sql
                .replace(plugin_category_active_predicate!(), "")
                .contains("ORDER BY"));
            assert!(!sql
                .replace(plugin_category_active_predicate!(), "")
                .contains("LIMIT"));
            assert!(!sql.contains("COUNT(*) OVER()"));
        }
        assert!(PLUGIN_CATALOG_COUNT_SQL.contains(plugin_policy_predicate!("$6", "$7")));
        assert!(PLUGIN_CATALOG_COUNT_SQL.ends_with(plugin_category_active_predicate!()));
        assert!(PLUGIN_CATALOG_COUNT_FEATURED_SQL.ends_with(" AND is_featured"));
        // The total is counted over the same caller audience as the page rows;
        // no tenant-wide state number may stand in for the filtered set.
        for sql in [PLUGIN_CATALOG_COUNT_SQL, PLUGIN_CATALOG_COUNT_FEATURED_SQL] {
            assert!(sql.contains(plugin_catalog_scope_predicate!("$2", "$3")));
            assert!(sql.contains(category_code_predicate!("$5")));
            assert!(sql.contains(plugin_keyword_predicate!("$4")));
            assert!(sql.contains(plugin_policy_predicate!("$6", "$7")));
        }
    }

    #[test]
    fn catalog_pages_apply_the_visibility_scope_and_admin_pages_do_not() {
        let scope = plugin_catalog_scope_predicate!("$2", "$3");
        for sql in CATALOG_PAGE_STATEMENTS {
            assert!(
                sql.contains(scope),
                "catalog page must scope every read to the caller"
            );
        }
        // The caller's own organization plus the declared tenant-global
        // catalog fallback; another organization's rows never pass.
        assert!(scope.contains("organization_id = $2::bigint"));
        assert!(scope.contains("organization_id = 0 AND $2::bigint <> 0 AND NOT EXISTS"));
        assert!(scope.contains("own_plugin.plugin_key = ai_plugin.plugin_key"));
        // Visibility branches: tenant/public discovery, organization pinned to
        // the caller, private pinned to both the organization and its owner.
        assert!(scope.contains("ai_plugin.visibility IN ('tenant', 'public')"));
        assert!(scope.contains(
            "ai_plugin.visibility = 'organization' AND ai_plugin.organization_id = $2::bigint"
        ));
        assert!(scope.contains(
            "ai_plugin.visibility = 'private' AND ai_plugin.organization_id = $2::bigint AND ai_plugin.owner_user_id = $3::bigint"
        ));

        // The admin inventory stays tenant-wide: no visibility scope at all.
        assert!(!PLUGIN_PAGE_SQL_ADMIN.contains(scope));
        assert!(!PLUGIN_PAGE_SQL_ADMIN.contains("visibility IN"));
        assert!(!PLUGIN_PAGE_SQL_ADMIN.contains("::bigint"));
    }

    /// The app featured-shelf read combines the caller's organization shelves
    /// with the verified tenant's tenant-global public/tenant shelves through
    /// the declared base-data fallback; the admin curation read binds the
    /// resolved organization exactly.
    #[test]
    fn featured_shelf_catalog_fallback_is_declared_and_admin_reads_stay_exact() {
        // The working copy uses CRLF on Windows; normalize before matching.
        let source = include_str!("postgres.rs").replace("\r\n", "\n");
        assert!(
            source.contains("AND organization_id = $3 AND lifecycle_status = 1"),
            "the admin shelf read binds the resolved organization exactly"
        );
        assert!(
            source.contains("AND shelf.organization_id = $3"),
            "the admin member projection binds the resolved organization exactly"
        );
        assert!(source.contains("own_shelf.shelf_code = ai_featured_shelf.shelf_code"));
        assert!(
            source.contains("own_shelf.shelf_code = shelf.shelf_code"),
            "the member query applies the same organization-shelf shadowing rule as the shelf query"
        );
        assert!(source.contains("shelf.visibility IN ('tenant', 'public')"));
        let declaration = include_str!("../../../specs/organization-global-fallback.json");
        assert!(declaration.contains("\"kind\": \"sdkwork.organization-global-fallback\""));
        assert!(declaration.contains("\"readOnly\": true"));
        assert!(declaration.contains("featuredShelves.list"));
        assert!(declaration.contains("ai_featured_shelf_item"));
        assert!(declaration
            .contains("crates/sdkwork-intelligence-plugins-repository-sqlx/src/postgres.rs"));
        assert!(!declaration.contains("\"readOnly\": false"));
    }

    /// Child rows bind the parent owner scope in every query and mutation;
    /// grants and featured-shelf members cannot drift across organizations.
    #[test]
    fn child_owner_scope_is_bound_in_queries_and_mutations() {
        let source = include_str!("postgres.rs").replace("\r\n", "\n");
        assert!(PLUGIN_SELECT.contains("vg.organization_id = ai_plugin.organization_id"));
        assert!(plugin_role_predicate!("$1")
            .contains("preview_grant.organization_id = ai_plugin.organization_id"));
        assert!(plugin_policy_predicate!("$1", "$2")
            .contains("visibility_grant.organization_id = ai_plugin.organization_id"));
        assert!(source.contains(
            "WHERE tenant_id = $1 AND organization_id = ANY($2) AND plugin_id = ANY($3)"
        ));
        assert!(source.contains(
            "ON CONFLICT (tenant_id, organization_id, featured_id, item_key) DO UPDATE SET"
        ));
        assert!(
            source.contains("WHERE tenant_id = $1 AND organization_id = $2 AND resource_id = $3")
        );
    }

    /// A TENANT login has sentinel scope `0`; it must count only the
    /// tenant-global plugins (`organization_id = 0`), never every organization.
    #[test]
    fn category_plugin_count_binds_the_resolved_organization_exactly() {
        // The working copy uses CRLF on Windows; normalize before matching.
        let source = include_str!("postgres.rs").replace("\r\n", "\n");
        let widened_scope = concat!("($3 = 0::bigint OR ", "organization_id = $3)");
        assert!(
            !source.contains(widened_scope),
            "category plugin count must not switch a TENANT login to every organization"
        );
        let exact_scope = concat!(
            "AND organization_id = $3",
            "\n          AND deleted_at IS NULL"
        );
        assert!(
            source.contains(exact_scope),
            "category plugin count must bind the resolved organization exactly"
        );
    }

    /// Category admin/single-row reads bind the resolved organization exactly;
    /// the app catalog list combines the caller's categories with the verified
    /// tenant's tenant-global taxonomy through the declared base-data fallback,
    /// and an organization code shadows the same tenant-global code.
    #[test]
    fn category_catalog_uses_declared_fallback_while_admin_reads_stay_exact() {
        let source = include_str!("postgres.rs").replace("\r\n", "\n");
        assert!(
            source.contains("WHERE tenant_id = $1 AND category_code = $2 AND organization_id = $3")
        );
        assert!(source.contains(
            "WHERE tenant_id = $1 AND category_code = $2 AND organization_id = $3\n          AND deleted_at IS NULL\n        LIMIT 1"
        ));
        assert!(
            CATEGORY_PAGE_SQL_ADMIN.contains("WHERE tenant_id = $1 AND organization_id = $7 AND ")
        );
        assert!(CATEGORY_PAGE_SQL_CATALOG.contains(catalog_category_scope_predicate!("$6")));
        assert!(!CATEGORY_PAGE_SQL_ADMIN.contains("organization_id = $7::bigint\n             OR"));
        assert!(!CATEGORY_PAGE_SQL_ADMIN.contains("own_category"));
        assert!(PLUGIN_CATEGORY_ACTIVE_PREDICATE
            .contains("pc.organization_id = ai_plugin.organization_id"));
        assert!(!PLUGIN_CATEGORY_ACTIVE_PREDICATE.contains("pc.tenant_id IN (0"));
        let declaration = include_str!("../../../specs/organization-global-fallback.json");
        assert!(declaration.contains("pluginCategories.list"));
        assert!(declaration.contains("marketplace.list"));
        assert!(declaration.contains("ai_plugin_category"));
    }
}
