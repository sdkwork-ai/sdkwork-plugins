use std::path::PathBuf;
use std::sync::Arc;

use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

use sdkwork_database_config::{DatabaseConfig, DatabaseEngine, DeploymentMode};
use sdkwork_database_drift::DriftEngine;
use sdkwork_database_lifecycle::LifecycleOrchestrator;
use sdkwork_database_spi::DefaultDatabaseModule;
use sdkwork_database_sqlx::{DatabasePool, PoolContext};

fn postgres_url() -> Option<String> {
    std::env::var("SDKWORK_PLUGINS_POSTGRES_URL")
        .ok()
        .filter(|value| !value.trim().is_empty())
}

async fn connect_admin(url: &str) -> PgPool {
    PgPoolOptions::new()
        .max_connections(1)
        .connect(url)
        .await
        .expect("connect plugins test database")
}

async fn schema_scoped_pool(url: &str, schema: &str) -> sqlx::postgres::PgPool {
    let statement = format!("SET search_path TO \"{schema}\"");
    PgPoolOptions::new()
        .max_connections(1)
        .after_connect(move |connection, _| {
            let statement = statement.clone();
            Box::pin(async move {
                sqlx::query(sqlx::AssertSqlSafe(statement))
                    .execute(&mut *connection)
                    .await?;
                Ok(())
            })
        })
        .connect(url)
        .await
        .expect("connect schema-scoped plugins database pool")
}

/// The committed contract's column list, logical types and nullability must
/// match the schema a fresh install produces, otherwise the readiness drift
/// gate rejects every boot of the plugins Host.
#[tokio::test]
async fn fresh_install_matches_the_committed_contract_without_drift() {
    let Some(url) = postgres_url() else {
        return;
    };
    let admin = connect_admin(&url).await;
    let schema = format!(
        "plugins_contract_drift_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    );
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .expect("create contract drift schema");

    let scoped = schema_scoped_pool(&url, &schema).await;
    let config = DatabaseConfig {
        engine: DatabaseEngine::Postgres,
        url: url.clone(),
        mode: DeploymentMode::Integrated,
        table_prefix: String::new(),
        ..Default::default()
    };
    let pool = DatabasePool::Postgres(scoped.clone(), PoolContext { config });
    let app_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("resolve workspace root");
    let module =
        Arc::new(DefaultDatabaseModule::from_app_root(&app_root).expect("load plugins module"));

    let orchestrator = LifecycleOrchestrator::new(pool.clone(), module.clone())
        .with_applied_by("plugins-contract-test");
    orchestrator.init().await.expect("init plugins schema");
    orchestrator.migrate().await.expect("migrate plugins schema");

    let report = DriftEngine::new(pool, module)
        .analyze()
        .await
        .expect("analyze plugins schema drift");
    assert_eq!(
        report.status, "clean",
        "contract drift detected: {:?}",
        report.diffs
    );
    assert_eq!(
        report.summary.error, 0,
        "error-level drift: {:?}",
        report.diffs
    );
    assert_eq!(
        report.summary.warn, 0,
        "warn-level drift: {:?}",
        report.diffs
    );

    scoped.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA \"{schema}\" CASCADE"
    )))
    .execute(&admin)
    .await
    .expect("drop contract drift schema");
    admin.close().await;
}
