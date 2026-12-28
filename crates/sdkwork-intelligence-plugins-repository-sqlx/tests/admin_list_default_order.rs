use std::sync::Arc;

use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

use sdkwork_id_core::SnowflakeIdGenerator;
use sdkwork_intelligence_plugins_repository_sqlx::SqlxPluginsRepository;
use sdkwork_intelligence_plugins_service::PluginsService;
use sdkwork_utils_rust::CatalogViewFilter;

const BASELINE: &str =
    include_str!("../../../database/ddl/baseline/postgres/0001_plugins_baseline.sql");

fn postgres_url() -> Option<String> {
    std::env::var("SDKWORK_PLUGINS_POSTGRES_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
}

async fn connect(url: &str) -> PgPool {
    PgPoolOptions::new()
        .max_connections(1)
        .connect(url)
        .await
        .expect("connect plugins test database")
}

fn schema_name(prefix: &str) -> String {
    format!(
        "{prefix}_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    )
}

/// Prepares one schema that holds the plugin baseline, then returns the
/// connected pool with that schema as its search path.
async fn prepare_schema(prefix: &str) -> Option<(PgPool, PgPool, String)> {
    let url = postgres_url()?;
    let admin = connect(&url).await;
    let schema = schema_name(prefix);
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .expect("create plugin test schema");
    let pool = connect(&url).await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "SET search_path TO \"{schema}\""
    )))
    .execute(&pool)
    .await
    .expect("set plugin test search path");
    sqlx::raw_sql(BASELINE)
        .execute(&pool)
        .await
        .expect("apply plugin baseline");
    Some((admin, pool, schema))
}

async fn drop_schema(admin: &PgPool, pool: PgPool, schema: &str) {
    pool.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA \"{schema}\" CASCADE"
    )))
    .execute(admin)
    .await
    .expect("drop plugin test schema");
    admin.close().await;
}

fn service(pool: &PgPool) -> PluginsService<SqlxPluginsRepository> {
    let generator = Arc::new(SnowflakeIdGenerator::new(901).expect("create generator"));
    PluginsService::new(SqlxPluginsRepository::new(pool.clone(), generator))
}

/// The admin plugin and category listings default to newest-first by creation,
/// with the id as the stable tie-break. A category's explicit admin
/// `sort_order` still wins; only equal `sort_order` values fall back to
/// newest-first. The catalog/marketplace ordering stays untouched.
#[tokio::test]
async fn admin_plugins_and_categories_default_to_newest_first() {
    let Some((admin, pool, schema)) = prepare_schema("plugins_admin_order").await else {
        return;
    };
    let service = service(&pool);

    sqlx::raw_sql(
        r#"
        INSERT INTO ai_plugin
            (id, uuid, tenant_id, organization_id, plugin_key, name, created_at, updated_at)
        VALUES
            (3101, 'plugin.order.1', 100001, 0, 'old-but-recently-updated', 'Old updated',
             '2024-01-01T00:00:00Z', '2024-06-01T00:00:00Z'),
            (3102, 'plugin.order.2', 100001, 0, 'newest-created-low-id', 'Newest low id',
             '2024-03-01T00:00:00Z', '2024-03-01T00:00:00Z'),
            (3103, 'plugin.order.3', 100001, 0, 'newest-created-high-id', 'Newest high id',
             '2024-03-01T00:00:00Z', '2024-03-01T00:00:00Z');
        "#,
    )
    .execute(&pool)
    .await
    .expect("insert ordered plugins");

    let expected_plugins = vec![
        "newest-created-high-id",
        "newest-created-low-id",
        "old-but-recently-updated",
    ];
    let (page, total) = service
        .list_plugins_page(
            100001,
            0,
            &CatalogViewFilter::all_data(),
            None,
            None,
            20,
            0,
        )
        .await
        .expect("admin plugin page");
    assert_eq!(total, 3);
    assert_eq!(
        page.iter().map(|record| record.plugin_key.as_str()).collect::<Vec<_>>(),
        expected_plugins,
        "admin plugin page defaults to created_at DESC, id DESC"
    );
    let listed = service
        .list_plugins(100001, 0)
        .await
        .expect("admin plugin list");
    assert_eq!(
        listed
            .iter()
            .map(|record| record.plugin_key.as_str())
            .collect::<Vec<_>>(),
        expected_plugins,
        "the unpaged admin plugin read shares the newest-first default"
    );

    sqlx::raw_sql(
        r#"
        INSERT INTO ai_plugin_category
            (id, uuid, tenant_id, organization_id, category_code, name, sort_order, created_at)
        VALUES
            (3201, 'category.order.1', 100001, 0, 'aaa-older-same-sort', 'Older same sort', 10,
             '2024-01-01T00:00:00Z'),
            (3202, 'category.order.2', 100001, 0, 'zzz-newer-same-sort', 'Newer same sort', 10,
             '2024-02-01T00:00:00Z'),
            (3203, 'category.order.3', 100001, 0, 'first-explicit-sort', 'First explicit sort',
             5, '2023-01-01T00:00:00Z'),
            (3204, 'category.order.4', 100001, 0, 'last-explicit-sort', 'Last explicit sort',
             20, '2024-03-01T00:00:00Z');
        "#,
    )
    .execute(&pool)
    .await
    .expect("insert ordered categories");

    let expected_categories = vec![
        "first-explicit-sort",
        "zzz-newer-same-sort",
        "aaa-older-same-sort",
        "last-explicit-sort",
    ];
    let (page, total) = service
        .list_categories_page(
            100001,
            0,
            &CatalogViewFilter::all_data(),
            None,
            None,
            20,
            0,
        )
        .await
        .expect("admin category page");
    assert_eq!(total, 4);
    assert_eq!(
        page.iter().map(|record| record.category_code.as_str()).collect::<Vec<_>>(),
        expected_categories,
        "admin category page keeps sort_order and uses created_at DESC, id DESC for ties"
    );
    let listed = service
        .list_categories(100001, 0)
        .await
        .expect("admin category list");
    assert_eq!(
        listed
            .iter()
            .map(|record| record.category_code.as_str())
            .collect::<Vec<_>>(),
        expected_categories,
        "the unpaged admin category read shares the same configured order"
    );

    drop_schema(&admin, pool, &schema).await;
}

/// Curated shelves and their members keep the administrator-configured
/// `sort_order`; they are not re-sorted by creation time.
#[tokio::test]
async fn admin_featured_shelves_keep_curated_order() {
    let Some((admin, pool, schema)) = prepare_schema("plugins_admin_featured_order").await else {
        return;
    };
    let service = service(&pool);

    sqlx::raw_sql(
        r#"
        INSERT INTO ai_featured_shelf
            (id, uuid, tenant_id, organization_id, shelf_code, scope, kind, title, sort_order,
             created_at)
        VALUES
            (3301, 'shelf.order.1', 100001, 0, 'zeta-first', 'plugin', 'collection', 'Zeta first',
             10, '2024-03-01T00:00:00Z'),
            (3302, 'shelf.order.2', 100001, 0, 'alpha-second', 'plugin', 'item', 'Alpha second',
             20, '2024-01-01T00:00:00Z');
        INSERT INTO ai_featured_shelf_item
            (id, uuid, tenant_id, featured_id, item_key, sort_order, created_at)
        VALUES
            (3401, 'shelf.item.order.1', 100001, 3301, 'zzz-first-member', 10,
             '2024-01-01T00:00:00Z'),
            (3402, 'shelf.item.order.2', 100001, 3301, 'aaa-second-member', 20,
             '2024-03-01T00:00:00Z'),
            (3403, 'shelf.item.order.3', 100001, 3302, 'alpha-second-shelf-member', 10,
             '2024-03-01T00:00:00Z');
        "#,
    )
    .execute(&pool)
    .await
    .expect("insert curated shelves");

    let shelves = service
        .list_featured_shelves(100001, 0, "plugin")
        .await
        .expect("admin featured shelves");
    assert_eq!(
        shelves
            .iter()
            .map(|shelf| shelf.shelf_code.as_str())
            .collect::<Vec<_>>(),
        vec!["zeta-first", "alpha-second"],
        "shelves keep their explicit sort_order"
    );
    assert_eq!(
        shelves[0]
            .items
            .iter()
            .map(|item| item.item_key.as_str())
            .collect::<Vec<_>>(),
        vec!["zzz-first-member", "aaa-second-member"],
        "members keep their explicit sort_order"
    );

    drop_schema(&admin, pool, &schema).await;
}
