use std::sync::Arc;

use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

use sdkwork_id_core::SnowflakeIdGenerator;
use sdkwork_intelligence_plugins_repository_sqlx::SqlxPluginsRepository;
use sdkwork_intelligence_plugins_service::PluginsService;
use sdkwork_plugins_contract::PluginLifecycleStatus;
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

async fn assert_summary_and_list_total(
    service: &PluginsService<SqlxPluginsRepository>,
    tenant_id: u64,
    organization_id: u64,
    category_code: Option<&str>,
    role_codes: Option<&str>,
    keyword: Option<&str>,
    lifecycle_status: Option<PluginLifecycleStatus>,
    expected: (i64, i64, i64, i64),
) {
    let filter = CatalogViewFilter::from_query(category_code, role_codes);
    let summary = service
        .summarize_plugins(
            tenant_id,
            organization_id,
            &filter,
            keyword,
            lifecycle_status,
        )
        .await
        .expect("summarize plugins");
    assert_eq!(
        (
            summary.total,
            summary.active,
            summary.draft,
            summary.featured
        ),
        expected,
        "tenant={tenant_id} org={organization_id} category={category_code:?} roles={role_codes:?} keyword={keyword:?} lifecycle={lifecycle_status:?}"
    );
    let (_, list_total) = service
        .list_plugins_page(
            tenant_id,
            organization_id,
            &filter,
            keyword,
            lifecycle_status,
            2,
            0,
        )
        .await
        .expect("list plugin page");
    assert_eq!(
        list_total, summary.total,
        "the summary total must equal the list total for the same filters"
    );
}

/// The backend aggregate is one SQL statement over every matching row in the
/// resolved tenant+organization scope. It shares the list's keyword, category,
/// role and lifecycle predicates, excludes soft-deleted rows, and matches the
/// list total while the page window only holds two rows.
#[tokio::test]
async fn admin_summary_aggregates_every_filtered_row_in_scope() {
    let Some((admin, pool, schema)) = prepare_schema("plugins_admin_summary").await else {
        return;
    };
    let service = service(&pool);

    sqlx::raw_sql(
        r#"
        INSERT INTO ai_plugin
            (id, uuid, tenant_id, organization_id, plugin_key, name, category_code,
             lifecycle_status, is_featured, role_restricted, deleted_at, created_at, updated_at)
        VALUES
            (5001, 'summary.5001', 101, 0, 'alpha-image-a', 'Alpha Image A',
             'image-processing', 1, TRUE, TRUE, NULL,
             '2024-01-01T00:00:00Z', '2024-01-02T00:00:00Z'),
            (5002, 'summary.5002', 101, 0, 'alpha-image-b', 'Alpha Image B',
             'image-processing', 1, FALSE, TRUE, NULL,
             '2024-01-03T00:00:00Z', '2024-01-04T00:00:00Z'),
            (5003, 'summary.5003', 101, 0, 'alpha-image-draft', 'Alpha Image Draft',
             'image-processing', 0, FALSE, TRUE, NULL,
             '2024-01-05T00:00:00Z', '2024-01-06T00:00:00Z'),
            (5004, 'summary.5004', 101, 0, 'alpha-image-open', 'Alpha Image Open',
             'image-processing', 1, TRUE, FALSE, NULL,
             '2024-01-07T00:00:00Z', '2024-01-08T00:00:00Z'),
            (5005, 'summary.5005', 101, 0, 'beta-audio', 'Beta Audio',
             'audio', 1, FALSE, TRUE, NULL,
             '2024-01-09T00:00:00Z', '2024-01-10T00:00:00Z'),
            (5006, 'summary.5006', 101, 0, 'alpha-deleted', 'Alpha Deleted',
             'image-processing', 1, TRUE, FALSE, '2024-06-01T00:00:00Z',
             '2024-01-11T00:00:00Z', '2024-06-01T00:00:00Z'),
            (5007, 'summary.5007', 101, 0, 'alpha-image-archived', 'Alpha Image Archived',
             'image-processing', 3, FALSE, FALSE, NULL,
             '2024-01-12T00:00:00Z', '2024-01-13T00:00:00Z'),
            (5010, 'summary.5010', 101, 3, 'org3-alpha-image', 'Org3 Alpha Image',
             'image-processing', 1, TRUE, FALSE, NULL,
             '2024-01-14T00:00:00Z', '2024-01-15T00:00:00Z'),
            (5011, 'summary.5011', 101, 3, 'org3-alpha-image-draft', 'Org3 Alpha Image Draft',
             'image-processing', 0, FALSE, FALSE, NULL,
             '2024-01-16T00:00:00Z', '2024-01-17T00:00:00Z'),
            (5020, 'summary.5020', 102, 0, 'tenant102-alpha', 'Tenant102 Alpha',
             'image-processing', 1, TRUE, FALSE, NULL,
             '2024-01-18T00:00:00Z', '2024-01-19T00:00:00Z');

        INSERT INTO plugin_visibility_grant (tenant_id, resource_id, role_code)
        VALUES
            (101, 5001, 'org_admin'),
            (101, 5002, 'org_admin'),
            (101, 5003, 'org_admin'),
            (101, 5005, 'org_finance');
        "#,
    )
    .execute(&pool)
    .await
    .expect("insert summary fixture");

    // Tenant 101 / organization 0 contains 6 live rows; the list window is 2.
    assert_summary_and_list_total(&service, 101, 0, None, None, None, None, (6, 4, 1, 2)).await;
    assert_summary_and_list_total(
        &service,
        101,
        0,
        None,
        None,
        Some("alpha"),
        None,
        (5, 3, 1, 2),
    )
    .await;
    assert_summary_and_list_total(
        &service,
        101,
        0,
        Some("image-processing"),
        None,
        None,
        None,
        (5, 3, 1, 2),
    )
    .await;
    assert_summary_and_list_total(
        &service,
        101,
        0,
        None,
        Some("org_admin"),
        None,
        None,
        (5, 3, 1, 2),
    )
    .await;
    assert_summary_and_list_total(
        &service,
        101,
        0,
        None,
        None,
        None,
        Some(PluginLifecycleStatus::Active),
        (4, 4, 0, 2),
    )
    .await;
    assert_summary_and_list_total(
        &service,
        101,
        0,
        None,
        None,
        None,
        Some(PluginLifecycleStatus::Draft),
        (1, 0, 1, 0),
    )
    .await;
    assert_summary_and_list_total(
        &service,
        101,
        0,
        Some("image-processing"),
        Some("org_admin"),
        Some("alpha"),
        None,
        (5, 3, 1, 2),
    )
    .await;

    // Organization and tenant boundaries are bound exactly; the tenant-global
    // scope `0` never sees organization 3 or tenant 102 rows.
    assert_summary_and_list_total(&service, 101, 3, None, None, None, None, (2, 1, 1, 1)).await;
    assert_summary_and_list_total(&service, 102, 0, None, None, None, None, (1, 1, 0, 1)).await;
    assert_summary_and_list_total(&service, 101, 99, None, None, None, None, (0, 0, 0, 0)).await;
    assert_summary_and_list_total(&service, 999, 0, None, None, None, None, (0, 0, 0, 0)).await;

    drop_schema(&admin, pool, &schema).await;
}
