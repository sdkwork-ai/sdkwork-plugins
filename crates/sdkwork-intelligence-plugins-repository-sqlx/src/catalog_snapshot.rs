//! In-process snapshot of one tenant's marketplace plugin catalog.
//!
//! The marketplace listing is read far more often than the catalog changes, and
//! every read pays the same indexed page statement, the maintained-count read and
//! three child-hydration round trips. This module keeps one ordered copy of the
//! tenant's catalog-visible rows in the process, so an unfiltered page is a
//! memory slice plus the same per-page child reads.
//!
//! The snapshot is keyed to the tenant's `plugin_catalog_state` row: that row is
//! bumped by every catalog write, so the shared refresher can skip a rebuild
//! while the generation is unchanged. A write that does not pass through
//! [`crate::SqlxPluginsRepository`] (an out-of-band import) must bump the state
//! row itself, otherwise the generation stays put and the published snapshot is
//! served until the next write or process restart.
//!
//! Only a caller-scope, newest-first, unfiltered request is served from here.
//! A keyword, a category selector, the featured shelf, the role policy, a
//! non-default sort or a tenant other than the snapshot's keep the existing
//! page statement.

use async_trait::async_trait;
use sdkwork_intelligence_plugins_service::PluginCatalogSort;
use sdkwork_plugins_contract::{PluginRecord, PluginVisibility};
use sdkwork_utils_rust::data_visibility::VisibilityFilter;
use sdkwork_utils_rust::CatalogViewFilter;
use sdkwork_web_bootstrap::CatalogLoader;
use sqlx::{PgPool, Row};

use crate::postgres::CATALOG_VISIBLE_FILTER;
use crate::postgres::PLUGIN_CATEGORY_ACTIVE_PREDICATE;
use crate::postgres::PLUGIN_SELECT;

/// The catalog generation probe: one primary-key read per refresh tick.
pub(crate) const PLUGIN_CATALOG_REVISION_SQL: &str =
    "SELECT revision FROM plugin_catalog_state WHERE tenant_id = $1";

/// Generation and maintained size in the same primary-key read, for a fill.
const PLUGIN_CATALOG_STATE_SQL: &str =
    "SELECT revision, item_count FROM plugin_catalog_state WHERE tenant_id = $1";

/// Seeds the tenant's state row from a fill that already counted the catalog.
const SEED_CATALOG_STATE_SQL: &str = "INSERT INTO plugin_catalog_state \
     (tenant_id, revision, item_count, refreshed_at) \
     VALUES ($1, 1, $2, CURRENT_TIMESTAMP) \
     ON CONFLICT (tenant_id) DO NOTHING";

/// One tenant's ordered catalog card rows plus the generation they represent.
///
/// `rows` is the exact projection and order the marketplace page returns
/// (`updated_at DESC, plugin_key ASC`), so a page is a slice of this vector.
#[derive(Debug, Clone)]
pub struct PluginCatalogSnapshot {
    /// The tenant these rows belong to; another tenant keeps the SQL path.
    pub tenant_id: u64,
    /// The `plugin_catalog_state.revision` the rows were read at.
    pub generation: u64,
    /// The tenant wide catalog size at `generation` (the maintained
    /// `item_count`), or `None` when the tenant has no state row yet. A page
    /// total is always counted from the caller-scoped rows, never from this
    /// tenant-wide number.
    pub total_items: Option<i64>,
    /// Catalog-visible plugin rows in page order.
    pub rows: Vec<PluginRecord>,
}

/// Reads and publishes one tenant's catalog snapshot.
pub struct PluginCatalogLoader {
    pool: PgPool,
    tenant_id: u64,
}

impl PluginCatalogLoader {
    /// Build a loader for one tenant.
    pub fn new(pool: PgPool, tenant_id: u64) -> Self {
        Self { pool, tenant_id }
    }

    /// The tenant this loader snapshots.
    pub fn tenant_id(&self) -> u64 {
        self.tenant_id
    }
}

/// Runs the catalog's whole-tenant ordered read with no limit or offset.
///
/// The projection is the card projection the marketplace page already returns,
/// so the page statement and the snapshot decode the same rows. The state row is
/// read first: a write that commits after it bumps the revision, so the next
/// probe notices and refills instead of publishing rows under a stale
/// generation. A missing state row means "no generation" (`0`) and the
/// refresher refills every tick until the row exists.
pub async fn read_plugin_catalog(
    pool: &PgPool,
    tenant_id: u64,
) -> Result<PluginCatalogSnapshot, String> {
    let state = sqlx::query(PLUGIN_CATALOG_STATE_SQL)
        .bind(tenant_id as i64)
        .fetch_optional(pool)
        .await
        .map_err(|error| format!("read plugin catalog state failed: {error}"))?;
    let (generation, total_hint) = match state.as_ref() {
        Some(row) => {
            let revision = row
                .try_get::<i64, _>("revision")
                .map_err(|error| format!("decode plugin catalog revision failed: {error}"))?;
            let item_count = row
                .try_get::<i64, _>("item_count")
                .map_err(|error| format!("decode plugin catalog size failed: {error}"))?;
            let revision = u64::try_from(revision)
                .map_err(|_| "plugin catalog revision is negative".to_string())?;
            (revision, Some(item_count))
        }
        None => (0, None),
    };

    let query = format!(
        r#"
        SELECT {PLUGIN_SELECT}
        FROM ai_plugin
        WHERE tenant_id = $1 AND {CATALOG_VISIBLE_FILTER}
          AND {category_active}
        ORDER BY updated_at DESC, plugin_key ASC
        "#,
        category_active = PLUGIN_CATEGORY_ACTIVE_PREDICATE
    );
    let rows = sqlx::query(sqlx::AssertSqlSafe(query.as_str()))
        .bind(tenant_id as i64)
        .fetch_all(pool)
        .await
        .map_err(|error| format!("read plugin catalog rows failed: {error}"))?;
    let rows = rows
        .iter()
        .map(row_to_record)
        .collect::<Result<Vec<_>, _>>()?;
    // A tenant that has never written a plugin has no state row, and without one
    // the page read would recompute the exact size on every request. The fill has
    // just counted the same rows under the same predicate, so seed the row from
    // it: the maintained count then exists from the first boot. `DO NOTHING`
    // keeps a row another process already created.
    let total_items = match total_hint {
        Some(count) => Some(count),
        None => {
            let count = rows.len() as i64;
            let _ = seed_plugin_catalog_state(pool, tenant_id, count).await;
            Some(count)
        }
    };
    Ok(PluginCatalogSnapshot {
        tenant_id,
        generation,
        total_items,
        rows,
    })
}

/// Create the tenant's state row from a fill that already counted the catalog.
///
/// Best-effort: a deployment whose role cannot write the row still serves the
/// snapshot, with the measured size for this generation.
async fn seed_plugin_catalog_state(
    pool: &PgPool,
    tenant_id: u64,
    item_count: i64,
) -> Result<(), String> {
    sqlx::query(SEED_CATALOG_STATE_SQL)
        .bind(tenant_id as i64)
        .bind(item_count)
        .execute(pool)
        .await
        .map(|_| ())
        .map_err(|error| format!("seed plugin catalog state failed: {error}"))
}

fn row_to_record(row: &sqlx::postgres::PgRow) -> Result<PluginRecord, String> {
    crate::postgres::row_to_plugin(row).map_err(|error| error.to_string())
}

#[async_trait]
impl CatalogLoader for PluginCatalogLoader {
    type Item = PluginCatalogSnapshot;

    async fn probe(&self) -> Result<Option<u64>, String> {
        let row = sqlx::query(PLUGIN_CATALOG_REVISION_SQL)
            .bind(self.tenant_id as i64)
            .fetch_optional(&self.pool)
            .await
            .map_err(|error| format!("probe plugin catalog generation failed: {error}"))?;
        match row {
            Some(row) => {
                let revision = row
                    .try_get::<i64, _>("revision")
                    .map_err(|error| format!("decode plugin catalog revision failed: {error}"))?;
                let revision = u64::try_from(revision)
                    .map_err(|_| "plugin catalog revision is negative".to_string())?;
                Ok(Some(revision))
            }
            // No state row: report "no generation" so every tick refills.
            None => Ok(None),
        }
    }

    async fn fill(&self) -> Result<(u64, Self::Item), String> {
        let snapshot = read_plugin_catalog(&self.pool, self.tenant_id).await?;
        Ok((snapshot.generation, snapshot))
    }
}

/// Whether one request is exactly the shape the snapshot preserves.
///
/// The snapshot holds the tenant's whole catalog-visible set in the default
/// order. A narrowing predicate (keyword, category, featured shelf, role
/// policy), a caller role scope, another sort or another tenant each select a
/// different set or order, so those keep the page statement.
fn snapshot_serves(
    snapshot: &PluginCatalogSnapshot,
    tenant_id: u64,
    filter: &CatalogViewFilter,
    featured_only: bool,
    sort: PluginCatalogSort,
    keyword: Option<&str>,
    visibility: &VisibilityFilter,
) -> bool {
    snapshot.tenant_id == tenant_id
        && sort == PluginCatalogSort::UpdatedAtDesc
        && filter.role_codes().is_empty()
        && !crate::postgres::catalog_page_is_narrowed(keyword, filter, featured_only, visibility)
}

/// The page statement's caller scope, applied in memory.
///
/// The caller's own organization rows plus the verified tenant's tenant-global
/// (`organization_id = 0`) rows are in scope, matching the declared base-data
/// fallback and `plugin_catalog_scope_predicate`. `private` rows require both
/// their owner and the resolved organization. Another organization's rows are
/// never in scope.
fn scope_allows(record: &PluginRecord, organization_id: u64, user_id: u64) -> bool {
    if record.organization_id != organization_id && record.organization_id != 0 {
        return false;
    }
    match record.visibility {
        PluginVisibility::Tenant | PluginVisibility::Public => true,
        PluginVisibility::Organization => record.organization_id == organization_id,
        PluginVisibility::Private => {
            record.organization_id == organization_id && record.owner_user_id == user_id
        }
    }
}

/// Slices one page out of the snapshot, or `None` when the shape is not the
/// unfiltered newest-first catalog.
///
/// The page total is counted from the rows left after the caller scope
/// (organization/owner audience) is applied, exactly like the statement path's
/// `COUNT(*)` over the same predicate set. The tenant-wide `total_items` hint
/// is deliberately not used: it includes other organizations' and owners' rows
/// the caller cannot see.
#[allow(clippy::too_many_arguments)]
pub(crate) fn page_from_snapshot(
    snapshot: &PluginCatalogSnapshot,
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
) -> Option<(Vec<PluginRecord>, i64)> {
    if !snapshot_serves(
        snapshot,
        tenant_id,
        filter,
        featured_only,
        sort,
        keyword,
        visibility,
    ) {
        return None;
    }
    let offset = usize::try_from(offset).ok()?;
    let limit = usize::try_from(limit).ok()?;
    // An active in-scope row owned by the caller's organization shadows the
    // tenant-global row with the same plugin key, mirroring the SQL catalog
    // scope predicate.
    let shadowed_keys: std::collections::HashSet<&str> = if organization_id == 0 {
        std::collections::HashSet::new()
    } else {
        snapshot
            .rows
            .iter()
            .filter(|record| record.organization_id == organization_id)
            .map(|record| record.plugin_key.as_str())
            .collect()
    };
    let visible = |record: &&PluginRecord| {
        scope_allows(record, organization_id, user_id)
            && !(organization_id != 0
                && record.organization_id == 0
                && shadowed_keys.contains(record.plugin_key.as_str()))
    };
    let items: Vec<PluginRecord> = snapshot
        .rows
        .iter()
        .filter(|record| visible(record))
        .skip(offset)
        .take(limit)
        .cloned()
        .collect();
    let total = i64::try_from(
        snapshot
            .rows
            .iter()
            .filter(|record| visible(record))
            .count(),
    )
    .unwrap_or(i64::MAX);
    Some((items, total))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::postgres::list_catalog_plugins_page;
    use sdkwork_plugins_contract::{
        PluginImplementationType, PluginInstallStatus, PluginLifecycleStatus,
    };
    use sdkwork_utils_rust::data_visibility::{VisibilityPolicy, VisibilityViewer};
    use sdkwork_web_bootstrap::CatalogCache;
    use sqlx::postgres::PgPoolOptions;
    use std::sync::Arc;

    fn open_visibility() -> VisibilityFilter {
        VisibilityFilter::new(&VisibilityPolicy::all_roles(), VisibilityViewer::default())
    }

    fn restricted_visibility() -> VisibilityFilter {
        VisibilityFilter::new(
            &VisibilityPolicy::role_restricted(),
            VisibilityViewer::default(),
        )
    }

    fn record(
        key: &str,
        visibility: PluginVisibility,
        organization_id: u64,
        owner_user_id: u64,
    ) -> PluginRecord {
        let value = serde_json::json!({
            "id": key.len().to_string(),
            "uuid": format!("plugin.{key}"),
            "organizationId": organization_id.to_string(),
            "ownerUserId": owner_user_id.to_string(),
            "pluginKey": key,
            "name": key,
            "description": null,
            "categoryId": null,
            "categoryCode": null,
            "versionLabel": "1.0.0",
            "provider": null,
            "implementationType": "sdkwork-native",
            "visibility": visibility.as_str(),
            "manifest": {},
            "source": null,
            "installStatus": "available",
            "tags": [],
            "allowedRoleCodes": [],
            "status": "active",
            "version": "1",
            "createdAt": "2026-01-01T00:00:00Z",
            "updatedAt": "2026-01-01T00:00:00Z"
        });
        serde_json::from_value(value).expect("plugin record fixture")
    }

    fn snapshot(rows: Vec<PluginRecord>) -> PluginCatalogSnapshot {
        PluginCatalogSnapshot {
            tenant_id: 100_001,
            generation: 7,
            total_items: Some(i64::try_from(rows.len()).expect("row count fits i64")),
            rows,
        }
    }

    fn cache(snapshot: PluginCatalogSnapshot) -> Arc<CatalogCache<PluginCatalogSnapshot>> {
        let cache = Arc::new(CatalogCache::new("plugins-test"));
        cache.publish(snapshot.generation, snapshot);
        cache
    }

    /// A pool whose statements can never run: any query fails to connect.
    ///
    /// The acquire timeout is short so the two tests that prove a statement was
    /// reached fail fast instead of waiting for the default 30 s acquire.
    fn unreachable_pool() -> PgPool {
        PgPoolOptions::new()
            .max_connections(1)
            .acquire_timeout(std::time::Duration::from_millis(200))
            .connect_lazy("postgres://catalog:catalog@127.0.0.1:1/unreachable")
            .expect("build a lazy test pool")
    }

    fn assert_reached_the_pool(error: &sdkwork_intelligence_plugins_service::PluginsServiceError) {
        let text = error.to_string().to_lowercase();
        assert!(
            text.contains("refused") || text.contains("connect"),
            "the request reached the pool: {error}"
        );
    }

    #[test]
    fn unfiltered_page_is_a_slice_of_the_ordered_snapshot() {
        let rows = vec![
            record("alpha", PluginVisibility::Tenant, 0, 0),
            record("beta", PluginVisibility::Public, 0, 0),
            record("gamma", PluginVisibility::Tenant, 0, 0),
        ];
        let snapshot = snapshot(rows);
        let (items, total) = page_from_snapshot(
            &snapshot,
            100_001,
            0,
            0,
            &CatalogViewFilter::all_data(),
            false,
            PluginCatalogSort::UpdatedAtDesc,
            None,
            2,
            1,
            &open_visibility(),
        )
        .expect("the unfiltered newest-first page is served from the snapshot");
        assert_eq!(
            items
                .iter()
                .map(|item| item.plugin_key.as_str())
                .collect::<Vec<_>>(),
            vec!["beta", "gamma"]
        );
        assert_eq!(total, 3, "the total is the tenant catalog size");
    }

    #[test]
    fn snapshot_page_keeps_the_caller_scope_and_counts_the_scoped_total() {
        let rows = vec![
            record("tenant", PluginVisibility::Tenant, 0, 0),
            record("mine", PluginVisibility::Organization, 5, 0),
            record("theirs", PluginVisibility::Organization, 6, 0),
            record("foreign-public", PluginVisibility::Public, 6, 0),
            record("owned", PluginVisibility::Private, 5, 42),
            record("owned-elsewhere", PluginVisibility::Private, 0, 42),
        ];
        let snapshot = snapshot(rows);
        let (items, total) = page_from_snapshot(
            &snapshot,
            100_001,
            5,
            42,
            &CatalogViewFilter::all_data(),
            false,
            PluginCatalogSort::UpdatedAtDesc,
            None,
            20,
            0,
            &open_visibility(),
        )
        .expect("the scoped unfiltered page is served from the snapshot");
        assert_eq!(
            items
                .iter()
                .map(|item| item.plugin_key.as_str())
                .collect::<Vec<_>>(),
            vec!["tenant", "mine", "owned"],
            "another organization's rows and a private row in another scope stay hidden"
        );
        assert_eq!(
            total, 3,
            "the total counts the caller-scoped rows, never the tenant-wide state count"
        );
    }

    #[test]
    fn snapshot_organization_shadows_tenant_global_key_and_tenant_reads_only_zero() {
        let rows = vec![
            record("shared", PluginVisibility::Public, 0, 0),
            record("shared", PluginVisibility::Organization, 5, 0),
            record("global", PluginVisibility::Public, 0, 0),
            record("foreign", PluginVisibility::Public, 6, 0),
        ];
        let snapshot = snapshot(rows);
        let (organization, total) = page_from_snapshot(
            &snapshot,
            100_001,
            5,
            0,
            &CatalogViewFilter::all_data(),
            false,
            PluginCatalogSort::UpdatedAtDesc,
            None,
            20,
            0,
            &open_visibility(),
        )
        .expect("organization page");
        let keys = organization
            .iter()
            .map(|item| item.plugin_key.as_str())
            .collect::<Vec<_>>();
        assert_eq!(keys, vec!["shared", "global"]);
        assert_eq!(organization[0].organization_id, 5);
        assert_eq!(total, 2);

        let (tenant, total) = page_from_snapshot(
            &snapshot,
            100_001,
            0,
            0,
            &CatalogViewFilter::all_data(),
            false,
            PluginCatalogSort::UpdatedAtDesc,
            None,
            20,
            0,
            &open_visibility(),
        )
        .expect("tenant page");
        let keys = tenant
            .iter()
            .map(|item| item.plugin_key.as_str())
            .collect::<Vec<_>>();
        assert_eq!(keys, vec!["shared", "global"]);
        assert_eq!(tenant[0].organization_id, 0);
        assert_eq!(total, 2);
    }

    #[test]
    fn snapshot_empty_page_beyond_the_scope_filtered_tail_keeps_the_scoped_total() {
        let rows = vec![
            record("tenant", PluginVisibility::Tenant, 0, 0),
            record("mine", PluginVisibility::Organization, 5, 0),
            record("theirs", PluginVisibility::Organization, 6, 0),
            record("owned", PluginVisibility::Private, 5, 42),
        ];
        let snapshot = snapshot(rows);
        let (items, total) = page_from_snapshot(
            &snapshot,
            100_001,
            5,
            42,
            &CatalogViewFilter::all_data(),
            false,
            PluginCatalogSort::UpdatedAtDesc,
            None,
            2,
            3,
            &open_visibility(),
        )
        .expect("the scoped page still uses the snapshot");
        assert!(
            items.is_empty(),
            "a page past the filtered tail has no items"
        );
        assert_eq!(total, 3, "the empty page still reports the scoped total");
    }

    #[test]
    fn a_tenant_without_a_state_row_counts_the_caller_scoped_rows() {
        let snapshot = PluginCatalogSnapshot {
            tenant_id: 100_001,
            generation: 0,
            total_items: None,
            rows: vec![
                record("tenant", PluginVisibility::Tenant, 0, 0),
                record("mine", PluginVisibility::Organization, 5, 0),
                record("theirs", PluginVisibility::Organization, 6, 0),
                record("owned", PluginVisibility::Private, 5, 42),
            ],
        };
        let (items, total) = page_from_snapshot(
            &snapshot,
            100_001,
            5,
            42,
            &CatalogViewFilter::all_data(),
            false,
            PluginCatalogSort::UpdatedAtDesc,
            None,
            20,
            0,
            &open_visibility(),
        )
        .expect("the unfiltered page is served from the snapshot");
        assert_eq!(
            items.len(),
            3,
            "the caller sees the tenant, its organization and its own private row"
        );
        assert_eq!(
            total, 3,
            "without a state row the total is the count of the caller-scoped set"
        );
    }

    #[test]
    fn filtering_sorting_and_other_tenants_never_read_the_snapshot() {
        let snapshot = snapshot(vec![record("alpha", PluginVisibility::Tenant, 0, 0)]);
        let all = CatalogViewFilter::all_data();
        let open = open_visibility();
        let serves = |filter: &CatalogViewFilter,
                      featured_only: bool,
                      sort: PluginCatalogSort,
                      keyword: Option<&str>,
                      visibility: &VisibilityFilter,
                      tenant_id: u64| {
            page_from_snapshot(
                &snapshot,
                tenant_id,
                0,
                0,
                filter,
                featured_only,
                sort,
                keyword,
                20,
                0,
                visibility,
            )
            .is_some()
        };

        assert!(serves(
            &all,
            false,
            PluginCatalogSort::UpdatedAtDesc,
            None,
            &open,
            100_001
        ));
        assert!(!serves(
            &all,
            false,
            PluginCatalogSort::UpdatedAtDesc,
            Some("alpha"),
            &open,
            100_001
        ));
        assert!(!serves(
            &CatalogViewFilter::from_query(Some("code-development"), None),
            false,
            PluginCatalogSort::UpdatedAtDesc,
            None,
            &open,
            100_001
        ));
        assert!(!serves(
            &all,
            true,
            PluginCatalogSort::UpdatedAtDesc,
            None,
            &open,
            100_001
        ));
        assert!(!serves(
            &all,
            false,
            PluginCatalogSort::UsageCountDesc,
            None,
            &open,
            100_001
        ));
        assert!(!serves(
            &all,
            false,
            PluginCatalogSort::UpdatedAtDesc,
            None,
            &restricted_visibility(),
            100_001
        ));
        assert!(!serves(
            &all,
            false,
            PluginCatalogSort::UpdatedAtDesc,
            None,
            &open,
            200_002
        ));
    }

    #[tokio::test]
    async fn an_unfiltered_request_does_not_run_the_page_statement() {
        // The catalog is populated but empty, so the page has no rows to
        // hydrate: reaching the pool at all would fail the assertion.
        let cache = cache(snapshot(Vec::new()));
        let (items, total) = list_catalog_plugins_page(
            &unreachable_pool(),
            Some(cache.as_ref()),
            100_001,
            0,
            0,
            &CatalogViewFilter::all_data(),
            false,
            PluginCatalogSort::UpdatedAtDesc,
            None,
            20,
            0,
            &open_visibility(),
        )
        .await
        .expect("an unfiltered page over a populated snapshot must not touch the pool");
        assert!(items.is_empty());
        assert_eq!(total, 0);
    }

    #[tokio::test]
    async fn a_keyword_request_still_runs_the_page_statement() {
        let cache = cache(snapshot(vec![record(
            "alpha",
            PluginVisibility::Tenant,
            0,
            0,
        )]));
        let error = list_catalog_plugins_page(
            &unreachable_pool(),
            Some(cache.as_ref()),
            100_001,
            0,
            0,
            &CatalogViewFilter::all_data(),
            false,
            PluginCatalogSort::UpdatedAtDesc,
            Some("alpha"),
            20,
            0,
            &open_visibility(),
        )
        .await
        .err()
        .expect("a narrowed request must run the page statement");
        assert_reached_the_pool(&error);
    }

    #[tokio::test]
    async fn an_empty_cache_falls_back_to_the_page_statement() {
        let empty = Arc::new(CatalogCache::<PluginCatalogSnapshot>::new("plugins-test"));
        let error = list_catalog_plugins_page(
            &unreachable_pool(),
            Some(empty.as_ref()),
            100_001,
            0,
            0,
            &CatalogViewFilter::all_data(),
            false,
            PluginCatalogSort::UpdatedAtDesc,
            None,
            20,
            0,
            &open_visibility(),
        )
        .await
        .err()
        .expect("an unpublished cache must fall back to the page statement");
        assert_reached_the_pool(&error);
    }

    #[test]
    fn snapshot_loader_probes_the_state_row() {
        assert_eq!(
            PLUGIN_CATALOG_REVISION_SQL,
            "SELECT revision FROM plugin_catalog_state WHERE tenant_id = $1"
        );
        assert_eq!(
            PLUGIN_CATALOG_STATE_SQL,
            "SELECT revision, item_count FROM plugin_catalog_state WHERE tenant_id = $1"
        );
    }

    #[test]
    fn fixture_records_carry_the_fields_the_loader_decodes() {
        let value = record("alpha", PluginVisibility::Tenant, 0, 0);
        assert_eq!(value.plugin_key, "alpha");
        assert_eq!(
            value.implementation_type,
            PluginImplementationType::SdkworkNative
        );
        assert_eq!(value.install_status, PluginInstallStatus::Available);
        assert_eq!(value.lifecycle_status, PluginLifecycleStatus::Active);
    }
}
