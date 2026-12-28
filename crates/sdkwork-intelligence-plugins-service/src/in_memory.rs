use sdkwork_featured_contract::{FeaturedShelfItemRecord, FeaturedShelfRecord};
use std::collections::HashMap;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Mutex;

use async_trait::async_trait;

use sdkwork_plugins_contract::{
    PluginCategoryRecord, PluginInstallationRecord, PluginLifecycleStatus, PluginRecord,
    PluginSummary, PluginVisibility, PublicMarketPublicationRecord, VisibilityPolicyRecord,
};
use sdkwork_utils_rust::data_visibility::VisibilityFilter;
use sdkwork_utils_rust::{uuid, CatalogViewFilter};

use crate::{
    FeaturedShelfAccessRecord, PluginCatalogSort, PluginsRepository, PluginsResult,
    PluginsServiceError,
};

fn map_poison<T>(_: T) -> PluginsServiceError {
    PluginsServiceError::Repository("in-memory plugins registry lock poisoned".to_string())
}

/// Resolved-category gate mirroring the SQL catalog predicate: a plugin
/// filed under a category whose registry row is not `active` stays hidden;
/// an uncategorized plugin or a code the registry does not hold stays
/// visible.
fn category_gate_allows(
    statuses: &HashMap<(u64, String), PluginLifecycleStatus>,
    organization_id: u64,
    category_code: Option<&str>,
) -> bool {
    match category_code.map(str::trim).filter(|code| !code.is_empty()) {
        None => true,
        Some(code) => statuses
            .get(&(organization_id, code.to_lowercase()))
            .is_none_or(|status| *status == PluginLifecycleStatus::Active),
    }
}

/// Whether a catalog reader may see the record. Mirrors the SQL catalog scope:
/// the caller's own organization rows plus the verified tenant's tenant-global
/// (`organization_id = 0`) rows are in scope. `private` rows require both their
/// owner and the resolved organization. Another organization's rows never pass.
fn plugin_in_scope(record: &PluginRecord, organization_id: u64, user_id: u64) -> bool {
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

fn contains_keyword(value: &str, keyword: &str) -> bool {
    value.to_lowercase().contains(keyword)
}

fn localized_values_match(values: &serde_json::Value, keyword: &str) -> bool {
    values.as_object().is_some_and(|entries| {
        entries.values().any(|value| {
            value
                .as_str()
                .is_some_and(|text| contains_keyword(text, keyword))
        })
    })
}

fn category_in_view(
    record: &PluginCategoryRecord,
    filter: &CatalogViewFilter,
    keyword: Option<&str>,
) -> bool {
    // Categories carry no role list, so the role half is the open-record case.
    if !filter.allows(Some(record.category_code.as_str()), &[]) {
        return false;
    }
    let Some(keyword) = keyword else {
        return true;
    };
    let keyword = keyword.to_lowercase();
    contains_keyword(&record.name, &keyword)
        || contains_keyword(&record.category_code, &keyword)
        || contains_keyword(record.description.as_deref().unwrap_or(""), &keyword)
        || localized_values_match(&record.name_locales, &keyword)
        || localized_values_match(&record.description_locales, &keyword)
}

fn plugin_in_view(
    record: &PluginRecord,
    filter: &CatalogViewFilter,
    keyword: Option<&str>,
) -> bool {
    if !filter.allows(record.category_code.as_deref(), &record.allowed_role_codes) {
        return false;
    }
    let Some(keyword) = keyword else {
        return true;
    };
    let keyword = keyword.to_lowercase();
    contains_keyword(&record.plugin_key, &keyword)
        || contains_keyword(&record.name, &keyword)
        || contains_keyword(record.description.as_deref().unwrap_or(""), &keyword)
        || contains_keyword(record.category_code.as_deref().unwrap_or(""), &keyword)
        || record
            .tags
            .iter()
            .any(|tag| contains_keyword(tag, &keyword))
        || localized_values_match(&record.name_locales, &keyword)
        || localized_values_match(&record.description_locales, &keyword)
}

/// Extracts one page from an already ordered, already filtered collection and
/// reports its filtered length as the total.
fn slice_page<T>(records: Vec<T>, limit: i64, offset: i64) -> (Vec<T>, i64) {
    let total = i64::try_from(records.len()).unwrap_or(i64::MAX);
    let offset = usize::try_from(offset).unwrap_or(usize::MAX);
    let limit = usize::try_from(limit).unwrap_or(0);
    let items = records.into_iter().skip(offset).take(limit).collect();
    (items, total)
}

/// The admin list and summary share this exact scope and filter pipeline:
/// resolved tenant rows, the caller's resolved organization, non-deleted
/// lifecycle rows, the catalog view filter, the keyword and the optional
/// lifecycle narrowing.
fn admin_filtered_plugins(
    records: Vec<PluginRecord>,
    organization_id: u64,
    filter: &CatalogViewFilter,
    keyword: Option<&str>,
    lifecycle_status: Option<PluginLifecycleStatus>,
) -> Vec<PluginRecord> {
    records
        .into_iter()
        .filter(|record| record.organization_id == organization_id)
        .filter(|record| record.lifecycle_status != PluginLifecycleStatus::Deleted)
        .filter(|record| plugin_in_view(record, filter, keyword))
        .filter(|record| lifecycle_status.is_none_or(|status| record.lifecycle_status == status))
        .collect()
}

/// Deterministic in-memory [`PluginsRepository`] for tests and local
/// development. Snowflake-free ids come from a monotonic counter so records
/// stay stable and unique within the process.
#[derive(Default)]
pub struct InMemoryPluginRepository {
    state: Mutex<InMemoryState>,
    next_id: AtomicI64,
}

#[derive(Default)]
struct InMemoryState {
    categories: HashMap<(u64, u64, String), PluginCategoryRecord>,
    plugins: HashMap<(u64, u64, String), PluginRecord>,
    /// Active public-market publication link per source `(tenant, org, key)`,
    /// holding the derived tenant-global (`organization_id = 0`) clone id.
    public_market_publications: HashMap<(u64, u64, String), u64>,
    installations: HashMap<(u64, u64, u64, String, String), PluginInstallationRecord>,
    /// Curated shelves by (tenant, scope); the in-memory store answers them as
    /// seeded and keeps no curation commands of its own.
    featured_shelves: HashMap<(u64, String), Vec<StoredFeaturedShelf>>,
    /// Per-tenant role-restriction policy. A missing row is the default
    /// (disabled, version 1), matching the PostgreSQL reader.
    visibility_policies: HashMap<(u64, u64), VisibilityPolicyRecord>,
}

#[derive(Clone)]
struct StoredFeaturedShelf {
    shelf: FeaturedShelfRecord,
    visibility: PluginVisibility,
    organization_id: u64,
    owner_user_id: u64,
    allowed_role_codes: Vec<String>,
}

impl StoredFeaturedShelf {
    fn public(shelf: FeaturedShelfRecord) -> Self {
        Self {
            shelf,
            visibility: PluginVisibility::Public,
            organization_id: 0,
            owner_user_id: 0,
            allowed_role_codes: Vec::new(),
        }
    }

    fn access(&self) -> FeaturedShelfAccessRecord {
        FeaturedShelfAccessRecord {
            shelf: self.shelf.clone(),
            visibility: self.visibility,
            organization_id: self.organization_id,
            owner_user_id: self.owner_user_id,
            allowed_role_codes: self.allowed_role_codes.clone(),
        }
    }
}

impl InMemoryPluginRepository {
    pub fn new() -> Self {
        Self::default()
    }

    /// Seeds one scope's curated shelves.
    ///
    /// The in-memory store keeps curation read-only: it is the test double for
    /// catalogs, and a test states the shelves it wants to read back.
    ///
    /// # Panics
    /// Panics when the state lock is poisoned, which only happens after another
    /// panic inside the store.
    pub fn seed_featured_shelves(
        &self,
        tenant_id: u64,
        scope: &str,
        shelves: Vec<FeaturedShelfRecord>,
    ) {
        let mut state = self.state.lock().expect("in-memory plugins store poisoned");
        state.featured_shelves.insert(
            (tenant_id, scope.to_string()),
            shelves
                .into_iter()
                .map(StoredFeaturedShelf::public)
                .collect(),
        );
    }

    /// Seeds curated shelves together with their own visibility and role
    /// grants, for tests that exercise the consuming shelf filter.
    ///
    /// # Panics
    /// Panics when the state lock is poisoned, which only happens after another
    /// panic inside the store.
    pub fn seed_featured_shelves_with_access(
        &self,
        tenant_id: u64,
        scope: &str,
        shelves: Vec<FeaturedShelfAccessRecord>,
    ) {
        let mut state = self.state.lock().expect("in-memory plugins store poisoned");
        state.featured_shelves.insert(
            (tenant_id, scope.to_string()),
            shelves
                .into_iter()
                .map(|record| StoredFeaturedShelf {
                    shelf: record.shelf,
                    visibility: record.visibility,
                    organization_id: record.organization_id,
                    owner_user_id: record.owner_user_id,
                    allowed_role_codes: record.allowed_role_codes,
                })
                .collect(),
        );
    }

    fn allocate_id(&self) -> i64 {
        self.next_id.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Lifecycle per (organization, lowercase category code), mirroring the
    /// SQL category gate that resolves each plugin's category in the plugin's
    /// own organization scope.
    async fn resolved_category_statuses(
        &self,
        tenant_id: u64,
    ) -> PluginsResult<HashMap<(u64, String), PluginLifecycleStatus>> {
        let state = self.state.lock().map_err(map_poison)?;
        Ok(state
            .categories
            .iter()
            .filter(|((tenant, _, _), _)| *tenant == tenant_id)
            .map(|((_, organization_id, _), category)| {
                (
                    (*organization_id, category.category_code.to_lowercase()),
                    category.lifecycle_status,
                )
            })
            .collect())
    }

    fn stamp_created(&self, created_at: &mut String, updated_at: &mut String, version: &mut i64) {
        let id = self.allocate_id();
        let timestamp = format!("1970-01-01T00:00:{:02}Z", id % 60);
        *created_at = timestamp.clone();
        *updated_at = timestamp;
        *version = id;
    }

    /// All tenant rows, including every organization; callers apply their
    /// organization predicate before returning data to a caller.
    async fn tenant_plugins(&self, tenant_id: u64) -> PluginsResult<Vec<PluginRecord>> {
        let state = self.state.lock().map_err(map_poison)?;
        let mut records: Vec<PluginRecord> = state
            .plugins
            .iter()
            .filter(|((tenant, _, _), _)| *tenant == tenant_id)
            .map(|(_, record)| record.clone())
            .collect();
        records.sort_by(|left, right| {
            right
                .created_at
                .cmp(&left.created_at)
                .then_with(|| right.id.cmp(&left.id))
        });
        Ok(records)
    }
}

#[async_trait]
impl PluginsRepository for InMemoryPluginRepository {
    async fn list_categories(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<Vec<PluginCategoryRecord>> {
        let state = self.state.lock().map_err(map_poison)?;
        let mut records: Vec<PluginCategoryRecord> = state
            .categories
            .iter()
            .filter(|((tenant, org, _), _)| *tenant == tenant_id && *org == organization_id)
            .map(|(_, record)| record.clone())
            .collect();
        records.sort_by(|left, right| {
            left.sort_order
                .cmp(&right.sort_order)
                .then_with(|| right.created_at.cmp(&left.created_at))
                .then_with(|| right.id.cmp(&left.id))
        });
        Ok(records)
    }

    async fn upsert_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        command: &crate::UpsertFeaturedShelfCommand,
    ) -> PluginsResult<FeaturedShelfRecord> {
        let mut state = self.state.lock().map_err(map_poison)?;
        let key = (tenant_id, command.scope.clone());
        let shelves = state.featured_shelves.entry(key).or_default();
        let existing = shelves.iter().position(|shelf| {
            shelf.shelf.shelf_code == command.shelf_code && shelf.organization_id == organization_id
        });
        let mut record = FeaturedShelfRecord {
            id: existing
                .map(|index| shelves[index].shelf.id.clone())
                .unwrap_or_else(|| self.allocate_id().to_string()),
            uuid: existing
                .map(|index| shelves[index].shelf.uuid.clone())
                .unwrap_or_else(uuid),
            shelf_code: command.shelf_code.clone(),
            scope: command.scope.clone(),
            kind: command.kind.clone(),
            title: command.title.clone(),
            description: command.description.clone(),
            title_locales: command.title_locales.clone(),
            description_locales: command.description_locales.clone(),
            artwork_url: command.artwork_url.clone(),
            sort_order: command.sort_order,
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
        };
        record.items.sort_by(|left, right| {
            left.sort_order
                .cmp(&right.sort_order)
                .then_with(|| left.item_key.cmp(&right.item_key))
        });
        let visibility = command
            .visibility
            .as_deref()
            .and_then(PluginVisibility::parse)
            .unwrap_or(PluginVisibility::Public);
        let owner_user_id = existing
            .map(|index| shelves[index].owner_user_id)
            .unwrap_or(operator_id);
        let stored = StoredFeaturedShelf {
            shelf: record.clone(),
            visibility,
            organization_id,
            owner_user_id,
            allowed_role_codes: command.allowed_role_codes.clone(),
        };
        match existing {
            Some(index) => shelves[index] = stored,
            None => shelves.push(stored),
        }
        shelves.sort_by(|left, right| {
            left.shelf
                .sort_order
                .cmp(&right.shelf.sort_order)
                .then_with(|| left.shelf.shelf_code.cmp(&right.shelf.shelf_code))
        });
        Ok(record)
    }

    async fn delete_featured_shelf(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
        shelf_code: &str,
    ) -> PluginsResult<()> {
        let mut state = self.state.lock().map_err(map_poison)?;
        if let Some(shelves) = state
            .featured_shelves
            .get_mut(&(tenant_id, scope.to_string()))
        {
            shelves.retain(|shelf| {
                shelf.shelf.shelf_code != shelf_code || shelf.organization_id != organization_id
            });
        }
        Ok(())
    }

    async fn list_featured_shelves(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> PluginsResult<Vec<FeaturedShelfRecord>> {
        let state = self.state.lock().map_err(map_poison)?;
        Ok(state
            .featured_shelves
            .get(&(tenant_id, scope.to_string()))
            .map(|shelves| {
                shelves
                    .iter()
                    .filter(|shelf| shelf.organization_id == organization_id)
                    .map(|shelf| shelf.shelf.clone())
                    .collect()
            })
            .unwrap_or_default())
    }

    async fn list_featured_shelves_with_access(
        &self,
        tenant_id: u64,
        organization_id: u64,
        scope: &str,
    ) -> PluginsResult<Vec<FeaturedShelfAccessRecord>> {
        let state = self.state.lock().map_err(map_poison)?;
        Ok(state
            .featured_shelves
            .get(&(tenant_id, scope.to_string()))
            .map(|shelves| {
                let own_codes: std::collections::HashSet<&str> = if organization_id == 0 {
                    std::collections::HashSet::new()
                } else {
                    shelves
                        .iter()
                        .filter(|shelf| shelf.organization_id == organization_id)
                        .map(|shelf| shelf.shelf.shelf_code.as_str())
                        .collect()
                };
                shelves
                    .iter()
                    .filter(|shelf| {
                        shelf.organization_id == organization_id
                            || (organization_id != 0
                                && shelf.organization_id == 0
                                && matches!(
                                    shelf.visibility,
                                    PluginVisibility::Tenant | PluginVisibility::Public
                                )
                                && !own_codes.contains(shelf.shelf.shelf_code.as_str()))
                    })
                    .map(StoredFeaturedShelf::access)
                    .collect()
            })
            .unwrap_or_default())
    }

    async fn list_catalog_categories(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<Vec<PluginCategoryRecord>> {
        let state = self.state.lock().map_err(map_poison)?;
        // An organization-owned live category shadows the tenant-global
        // category with the same code, mirroring the SQL catalog scope.
        let own_codes: std::collections::HashSet<String> = state
            .categories
            .iter()
            .filter_map(|((tenant, org, code), _)| {
                (*tenant == tenant_id && *org == organization_id).then(|| code.to_lowercase())
            })
            .collect();
        let mut records: Vec<PluginCategoryRecord> = state
            .categories
            .iter()
            .filter(|((tenant, org, code), record)| {
                *tenant == tenant_id
                    && (*org == organization_id
                        || (organization_id != 0
                            && *org == 0
                            && !own_codes.contains(&code.to_lowercase())
                            && record.lifecycle_status == PluginLifecycleStatus::Active))
                    && record.lifecycle_status == PluginLifecycleStatus::Active
            })
            .map(|(_, record)| record.clone())
            .collect();
        // The catalog registry keeps its name-based tie-break; the admin
        // listing above is the surface whose default is newest-first.
        records.sort_by(|left, right| {
            left.sort_order
                .cmp(&right.sort_order)
                .then_with(|| left.category_code.cmp(&right.category_code))
        });
        Ok(records)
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
        let records = self.list_categories(tenant_id, organization_id).await?;
        let filtered = records
            .into_iter()
            .filter(|record| category_in_view(record, filter, keyword))
            .filter(|record| {
                lifecycle_status.is_none_or(|status| record.lifecycle_status == status)
            })
            .collect();
        Ok(slice_page(filtered, limit, offset))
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
        let records = self
            .list_catalog_categories(tenant_id, organization_id)
            .await?;
        let filtered = records
            .into_iter()
            .filter(|record| category_in_view(record, filter, keyword))
            .collect();
        Ok(slice_page(filtered, limit, offset))
    }

    async fn get_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_code: &str,
    ) -> PluginsResult<PluginCategoryRecord> {
        let state = self.state.lock().map_err(map_poison)?;
        state
            .categories
            .get(&(tenant_id, organization_id, category_code.to_string()))
            .cloned()
            .ok_or_else(|| PluginsServiceError::NotFound(category_code.to_string()))
    }

    async fn create_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        _operator_id: u64,
        record: PluginCategoryRecord,
    ) -> PluginsResult<Option<PluginCategoryRecord>> {
        let mut state = self.state.lock().map_err(map_poison)?;
        let key = (tenant_id, organization_id, record.category_code.clone());
        if state.categories.contains_key(&key) {
            return Ok(None);
        }
        let mut created = record;
        created.organization_id = organization_id;
        created.id = self.allocate_id();
        created.uuid = uuid();
        self.stamp_created(
            &mut created.created_at,
            &mut created.updated_at,
            &mut created.version,
        );
        state.categories.insert(key, created.clone());
        Ok(Some(created))
    }

    async fn update_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        _operator_id: u64,
        category_code: &str,
        record: PluginCategoryRecord,
    ) -> PluginsResult<PluginCategoryRecord> {
        let mut state = self.state.lock().map_err(map_poison)?;
        let key = (tenant_id, organization_id, category_code.to_string());
        let Some(existing) = state.categories.get(&key) else {
            return Err(PluginsServiceError::NotFound(category_code.to_string()));
        };
        let mut updated = record;
        updated.id = existing.id;
        updated.uuid = existing.uuid.clone();
        updated.created_at = existing.created_at.clone();
        updated.updated_at = existing.created_at.clone();
        updated.version = existing.version + 1;
        state.categories.insert(key, updated.clone());
        Ok(updated)
    }

    async fn set_categories_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        _operator_id: u64,
        source_status: PluginLifecycleStatus,
        target_status: PluginLifecycleStatus,
    ) -> PluginsResult<u64> {
        let mut state = self.state.lock().map_err(map_poison)?;
        let mut moved = 0_u64;
        for ((key_tenant, key_organization, _), record) in state.categories.iter_mut() {
            if *key_tenant != tenant_id
                || *key_organization != organization_id
                || record.lifecycle_status != source_status
            {
                continue;
            }
            record.lifecycle_status = target_status;
            record.version += 1;
            moved += 1;
        }
        Ok(moved)
    }

    async fn delete_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        _operator_id: u64,
        category_code: &str,
    ) -> PluginsResult<PluginCategoryRecord> {
        let mut state = self.state.lock().map_err(map_poison)?;
        let key = (tenant_id, organization_id, category_code.to_string());
        let Some(existing) = state.categories.get(&key) else {
            return Err(PluginsServiceError::NotFound(category_code.to_string()));
        };
        let mut deleted = existing.clone();
        deleted.lifecycle_status = PluginLifecycleStatus::Deleted;
        deleted.version = existing.version + 1;
        state.categories.remove(&key);
        Ok(deleted)
    }

    async fn count_plugins_in_category(
        &self,
        tenant_id: u64,
        organization_id: u64,
        category_code: &str,
    ) -> PluginsResult<i64> {
        let state = self.state.lock().map_err(map_poison)?;
        let count = state
            .plugins
            .iter()
            .filter(|((tenant, _, _), record)| {
                *tenant == tenant_id
                    && record.organization_id == organization_id
                    && record.category_code.as_deref() == Some(category_code)
                    && record.lifecycle_status != PluginLifecycleStatus::Deleted
            })
            .count();
        Ok(i64::try_from(count).unwrap_or(i64::MAX))
    }

    async fn apply_category_order(
        &self,
        tenant_id: u64,
        organization_id: u64,
        _operator_id: u64,
        orders: &[(i64, i32)],
    ) -> PluginsResult<()> {
        let mut state = self.state.lock().map_err(map_poison)?;
        let by_id = state
            .categories
            .iter()
            .filter(|((tenant, org, _), _)| *tenant == tenant_id && *org == organization_id)
            .map(|((_, _, code), record)| (record.id, code.clone()))
            .collect::<HashMap<_, _>>();
        for (id, sort_order) in orders {
            let Some(code) = by_id.get(id) else {
                continue;
            };
            if let Some(record) =
                state
                    .categories
                    .get_mut(&(tenant_id, organization_id, code.clone()))
            {
                record.sort_order = *sort_order;
                record.version = record.version.saturating_add(1);
            }
        }
        Ok(())
    }

    async fn list_plugins(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<Vec<PluginRecord>> {
        let mut records = self.tenant_plugins(tenant_id).await?;
        records.retain(|record| record.organization_id == organization_id);
        Ok(records)
    }

    async fn list_catalog_plugins(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        visibility: &VisibilityFilter,
    ) -> PluginsResult<Vec<PluginRecord>> {
        let statuses = self.resolved_category_statuses(tenant_id).await?;
        let mut records = self.tenant_plugins(tenant_id).await?;
        // An active organization row shadows the tenant-global row with the
        // same plugin key, mirroring the SQL catalog scope predicate.
        let own_keys: std::collections::HashSet<String> = if organization_id == 0 {
            std::collections::HashSet::new()
        } else {
            records
                .iter()
                .filter(|record| {
                    record.organization_id == organization_id
                        && record.lifecycle_status == PluginLifecycleStatus::Active
                })
                .map(|record| record.plugin_key.clone())
                .collect()
        };
        records.retain(|record| {
            record.lifecycle_status == PluginLifecycleStatus::Active
                && plugin_in_scope(record, organization_id, user_id)
                && !(organization_id != 0
                    && record.organization_id == 0
                    && own_keys.contains(&record.plugin_key))
                && category_gate_allows(
                    &statuses,
                    record.organization_id,
                    record.category_code.as_deref(),
                )
                && visibility.allows_record(
                    !record.allowed_role_codes.is_empty(),
                    &record.allowed_role_codes,
                )
        });
        // The marketplace newest-first order is still driven by `updated_at`;
        // only the admin default moved to creation time.
        records.sort_by(|left, right| {
            right
                .updated_at
                .cmp(&left.updated_at)
                .then_with(|| left.plugin_key.cmp(&right.plugin_key))
        });
        Ok(records)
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
        let records = admin_filtered_plugins(
            self.tenant_plugins(tenant_id).await?,
            organization_id,
            filter,
            keyword,
            lifecycle_status,
        );
        Ok(slice_page(records, limit, offset))
    }

    async fn list_public_plugins_page(
        &self,
        tenant_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        limit: i64,
        offset: i64,
    ) -> PluginsResult<(Vec<PluginRecord>, i64)> {
        let records = self
            .tenant_plugins(tenant_id)
            .await?
            .into_iter()
            .filter(|record| {
                record.organization_id == 0
                    && record.lifecycle_status == PluginLifecycleStatus::Active
                    && record.visibility != PluginVisibility::Private
                    && plugin_in_view(record, filter, keyword)
            })
            .collect::<Vec<_>>();
        Ok(slice_page(records, limit, offset))
    }

    async fn get_public_plugin(
        &self,
        tenant_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PluginRecord> {
        let records = self.tenant_plugins(tenant_id).await?;
        records
            .into_iter()
            .find(|record| {
                record.plugin_key == plugin_key
                    && record.organization_id == 0
                    && record.lifecycle_status == PluginLifecycleStatus::Active
                    && record.visibility != PluginVisibility::Private
            })
            .ok_or_else(|| PluginsServiceError::NotFound(plugin_key.to_string()))
    }

    async fn import_public_plugin(
        &self,
        _tenant_id: u64,
        _organization_id: u64,
        _operator_id: u64,
        _plugin_key: &str,
    ) -> PluginsResult<PluginRecord> {
        Err(PluginsServiceError::Repository(
            "the in-memory plugins repository does not implement import_public_plugin".to_string(),
        ))
    }

    async fn publish_public_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        operator_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PublicMarketPublicationRecord> {
        let mut state = self.state.lock().map_err(map_poison)?;
        let source_key = (tenant_id, organization_id, plugin_key.to_string());
        let Some(source) = state.plugins.get(&source_key).cloned() else {
            return Err(PluginsServiceError::NotFound(plugin_key.to_string()));
        };
        if source.lifecycle_status != PluginLifecycleStatus::Active {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "plugin {plugin_key} must be active to publish to the public market"
            )));
        }
        if source.visibility == PluginVisibility::Private {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "private plugin {plugin_key} cannot be published to the public market"
            )));
        }
        if state.public_market_publications.contains_key(&source_key) {
            return Err(PluginsServiceError::Conflict(format!(
                "plugin {plugin_key} is already published to the public market"
            )));
        }
        let public_key = (tenant_id, 0, plugin_key.to_string());
        if state.plugins.contains_key(&public_key) {
            return Err(PluginsServiceError::Conflict(format!(
                "a public market plugin already uses this key: {plugin_key}"
            )));
        }
        let new_id = self.allocate_id();
        let timestamp = format!("1970-01-01T00:00:{:02}Z", new_id % 60);
        let mut clone = source.clone();
        clone.id = new_id;
        clone.uuid = uuid();
        clone.organization_id = 0;
        clone.owner_user_id = operator_id;
        clone.visibility = PluginVisibility::Public;
        clone.lifecycle_status = PluginLifecycleStatus::Active;
        clone.featured = false;
        clone.featured_order = 0;
        clone.featured_title_locales = serde_json::json!({});
        clone.featured_description_locales = serde_json::json!({});
        clone.featured_image_url = None;
        clone.usage_count = 0;
        clone.version = 1;
        clone.created_at = timestamp.clone();
        clone.updated_at = timestamp;
        state.plugins.insert(public_key, clone);
        state
            .public_market_publications
            .insert(source_key, new_id as u64);
        Ok(PublicMarketPublicationRecord {
            source_id: source.id as u64,
            source_key: plugin_key.to_string(),
            public_id: new_id as u64,
        })
    }

    async fn unpublish_public_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<()> {
        let mut state = self.state.lock().map_err(map_poison)?;
        let source_key = (tenant_id, organization_id, plugin_key.to_string());
        let Some(public_id) = state.public_market_publications.get(&source_key).copied() else {
            return Err(PluginsServiceError::NotFound(format!(
                "plugin {plugin_key} is not published to the public market"
            )));
        };
        let public_key = (tenant_id, 0, plugin_key.to_string());
        let matches = state
            .plugins
            .get(&public_key)
            .is_some_and(|record| record.id as u64 == public_id);
        if !matches {
            return Err(PluginsServiceError::NotFound(format!(
                "public market publication for plugin {plugin_key} was not found"
            )));
        }
        state.plugins.remove(&public_key);
        state.public_market_publications.remove(&source_key);
        Ok(())
    }

    async fn list_public_plugin_publications(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<Vec<PublicMarketPublicationRecord>> {
        let state = self.state.lock().map_err(map_poison)?;
        let mut records = state
            .public_market_publications
            .iter()
            .filter(|((tenant, org, _), _)| *tenant == tenant_id && *org == organization_id)
            .filter_map(|((_, _, key), public_id)| {
                let source = state
                    .plugins
                    .get(&(tenant_id, organization_id, key.clone()))?;
                Some(PublicMarketPublicationRecord {
                    source_id: source.id as u64,
                    source_key: key.clone(),
                    public_id: *public_id,
                })
            })
            .collect::<Vec<_>>();
        records.sort_by(|left, right| left.source_key.cmp(&right.source_key));
        Ok(records)
    }

    async fn summarize_plugins(
        &self,
        tenant_id: u64,
        organization_id: u64,
        filter: &CatalogViewFilter,
        keyword: Option<&str>,
        lifecycle_status: Option<PluginLifecycleStatus>,
    ) -> PluginsResult<PluginSummary> {
        let records = admin_filtered_plugins(
            self.tenant_plugins(tenant_id).await?,
            organization_id,
            filter,
            keyword,
            lifecycle_status,
        );
        let count_status = |status: PluginLifecycleStatus| {
            i64::try_from(
                records
                    .iter()
                    .filter(|record| record.lifecycle_status == status)
                    .count(),
            )
            .unwrap_or(i64::MAX)
        };
        let featured = i64::try_from(records.iter().filter(|record| record.featured).count())
            .unwrap_or(i64::MAX);
        Ok(PluginSummary {
            total: i64::try_from(records.len()).unwrap_or(i64::MAX),
            active: count_status(PluginLifecycleStatus::Active),
            draft: count_status(PluginLifecycleStatus::Draft),
            featured,
        })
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
        let records = self
            .list_catalog_plugins(tenant_id, organization_id, user_id, visibility)
            .await?;
        let filtered = records
            .into_iter()
            .filter(|record| !featured_only || record.featured)
            .filter(|record| plugin_in_view(record, filter, keyword))
            .collect::<Vec<_>>();
        let filtered = if featured_only {
            let mut sorted = filtered;
            sorted.sort_by(|left, right| {
                left.featured_order
                    .cmp(&right.featured_order)
                    .then_with(|| right.usage_count.cmp(&left.usage_count))
                    .then_with(|| left.plugin_key.cmp(&right.plugin_key))
            });
            sorted
        } else {
            match sort {
                PluginCatalogSort::UpdatedAtDesc => filtered,
                PluginCatalogSort::UsageCountDesc => {
                    let mut sorted = filtered;
                    sorted.sort_by(|left, right| {
                        right
                            .usage_count
                            .cmp(&left.usage_count)
                            .then_with(|| left.plugin_key.cmp(&right.plugin_key))
                    });
                    sorted
                }
            }
        };
        Ok(slice_page(filtered, limit, offset))
    }

    async fn get_catalog_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        plugin_key: &str,
        visibility: &VisibilityFilter,
    ) -> PluginsResult<Option<PluginRecord>> {
        let statuses = self.resolved_category_statuses(tenant_id).await?;
        let state = self.state.lock().map_err(map_poison)?;
        let own = state
            .plugins
            .get(&(tenant_id, organization_id, plugin_key.to_string()));
        let candidate = if organization_id != 0
            && own.is_some_and(|record| record.lifecycle_status == PluginLifecycleStatus::Active)
        {
            own
        } else if organization_id != 0 {
            state.plugins.get(&(tenant_id, 0, plugin_key.to_string()))
        } else {
            own
        };
        Ok(candidate
            .filter(|record| {
                record.lifecycle_status == PluginLifecycleStatus::Active
                    && plugin_in_scope(record, organization_id, user_id)
                    && category_gate_allows(
                        &statuses,
                        record.organization_id,
                        record.category_code.as_deref(),
                    )
                    && visibility.allows_record(
                        !record.allowed_role_codes.is_empty(),
                        &record.allowed_role_codes,
                    )
            })
            .cloned())
    }

    async fn get_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
    ) -> PluginsResult<VisibilityPolicyRecord> {
        let state = self.state.lock().map_err(map_poison)?;
        Ok(state
            .visibility_policies
            .get(&(tenant_id, organization_id))
            .cloned()
            .unwrap_or(VisibilityPolicyRecord {
                role_restriction_enabled: false,
                version: 1,
                updated_at: String::new(),
                updated_by: 0,
            }))
    }

    async fn update_visibility_policy(
        &self,
        tenant_id: u64,
        organization_id: u64,
        role_restriction_enabled: bool,
        expected_version: u64,
        updated_by: u64,
    ) -> PluginsResult<VisibilityPolicyRecord> {
        let mut state = self.state.lock().map_err(map_poison)?;
        let existing = state
            .visibility_policies
            .get(&(tenant_id, organization_id))
            .cloned();
        let version = match existing {
            None if expected_version > 1 => {
                return Err(PluginsServiceError::Conflict(
                    "visibility policy was created concurrently".to_string(),
                ));
            }
            None => 1,
            Some(record) if record.version != expected_version => {
                return Err(PluginsServiceError::Conflict(
                    "visibility policy version changed".to_string(),
                ));
            }
            Some(record) => record.version.saturating_add(1),
        };
        let record = VisibilityPolicyRecord {
            role_restriction_enabled,
            version,
            updated_at: String::new(),
            updated_by,
        };
        state
            .visibility_policies
            .insert((tenant_id, organization_id), record.clone());
        Ok(record)
    }

    async fn get_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PluginRecord> {
        let state = self.state.lock().map_err(map_poison)?;
        state
            .plugins
            .get(&(tenant_id, organization_id, plugin_key.to_string()))
            .cloned()
            .ok_or_else(|| PluginsServiceError::NotFound(plugin_key.to_string()))
    }

    async fn create_plugin(
        &self,
        tenant_id: u64,
        _operator_id: u64,
        record: PluginRecord,
    ) -> PluginsResult<PluginRecord> {
        let mut state = self.state.lock().map_err(map_poison)?;
        let key = (tenant_id, record.organization_id, record.plugin_key.clone());
        if state.plugins.contains_key(&key) {
            return Err(PluginsServiceError::InvalidArgument(format!(
                "plugin_key already exists: {}",
                record.plugin_key
            )));
        }
        let mut created = record;
        created.id = self.allocate_id();
        created.uuid = uuid();
        self.stamp_created(
            &mut created.created_at,
            &mut created.updated_at,
            &mut created.version,
        );
        state.plugins.insert(key, created.clone());
        Ok(created)
    }

    async fn update_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        _operator_id: u64,
        plugin_key: &str,
        record: PluginRecord,
    ) -> PluginsResult<PluginRecord> {
        let mut state = self.state.lock().map_err(map_poison)?;
        let key = (tenant_id, organization_id, plugin_key.to_string());
        let Some(existing) = state.plugins.get(&key) else {
            return Err(PluginsServiceError::NotFound(plugin_key.to_string()));
        };
        let mut updated = record;
        updated.id = existing.id;
        updated.uuid = existing.uuid.clone();
        updated.created_at = existing.created_at.clone();
        updated.updated_at = existing.updated_at.clone();
        updated.version = existing.version + 1;
        state.plugins.insert(key, updated.clone());
        Ok(updated)
    }

    async fn set_plugins_status(
        &self,
        tenant_id: u64,
        organization_id: u64,
        _operator_id: u64,
        source_status: PluginLifecycleStatus,
        target_status: PluginLifecycleStatus,
        category_code: Option<&str>,
    ) -> PluginsResult<u64> {
        let mut state = self.state.lock().map_err(map_poison)?;
        let narrowed = category_code
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_lowercase);
        let mut moved = 0_u64;
        for ((key_tenant, key_organization, _), record) in state.plugins.iter_mut() {
            if *key_tenant != tenant_id
                || *key_organization != organization_id
                || record.organization_id != organization_id
                || record.lifecycle_status != source_status
            {
                continue;
            }
            if let Some(expected) = &narrowed {
                let filed = record
                    .category_code
                    .as_deref()
                    .map(|code| code.to_lowercase())
                    .unwrap_or_default();
                if filed != *expected {
                    continue;
                }
            }
            record.lifecycle_status = target_status;
            record.version += 1;
            moved += 1;
        }
        Ok(moved)
    }

    async fn delete_plugin(
        &self,
        tenant_id: u64,
        organization_id: u64,
        plugin_key: &str,
    ) -> PluginsResult<PluginRecord> {
        let mut state = self.state.lock().map_err(map_poison)?;
        let key = (tenant_id, organization_id, plugin_key.to_string());
        let Some(existing) = state.plugins.get(&key) else {
            return Err(PluginsServiceError::NotFound(plugin_key.to_string()));
        };
        let mut deleted = existing.clone();
        deleted.lifecycle_status = sdkwork_plugins_contract::PluginLifecycleStatus::Deleted;
        state.plugins.remove(&key);
        Ok(deleted)
    }

    async fn sync_installation(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        mut record: PluginInstallationRecord,
    ) -> PluginsResult<PluginInstallationRecord> {
        let mut state = self.state.lock().map_err(map_poison)?;
        let key = (
            tenant_id,
            organization_id,
            user_id,
            record.host_id.clone(),
            record.plugin_key.clone(),
        );
        if let Some(existing) = state.installations.get(&key) {
            record.id = existing.id;
        } else {
            record.id = self.allocate_id();
        }
        let id = record.id;
        record.synchronized_at = format!("1970-01-01T00:00:{:02}Z", id % 60);
        if record.status == sdkwork_plugins_contract::PluginInstallationStatus::Removed {
            record.removed_at = Some(record.synchronized_at.clone());
        } else {
            record.removed_at = None;
        }
        state.installations.insert(key, record.clone());
        Ok(record)
    }

    async fn get_installation(
        &self,
        tenant_id: u64,
        organization_id: u64,
        user_id: u64,
        host_id: &str,
        plugin_key: &str,
    ) -> PluginsResult<Option<PluginInstallationRecord>> {
        let state = self.state.lock().map_err(map_poison)?;
        Ok(state
            .installations
            .get(&(
                tenant_id,
                organization_id,
                user_id,
                host_id.to_string(),
                plugin_key.to_string(),
            ))
            .cloned())
    }
}
