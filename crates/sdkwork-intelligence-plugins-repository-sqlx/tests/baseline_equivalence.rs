use std::path::PathBuf;

use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};

const FRESH_BASELINE: &str =
    include_str!("../../../database/ddl/baseline/postgres/0001_plugins_baseline.sql");
const PRE_FOLD_BASELINE: &str = include_str!("fixtures/plugins_pre_fold_baseline.sql");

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
        .expect("connect plugin test database")
}

async fn create_schema(admin: &PgPool, schema: &str) {
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(admin)
        .await
        .expect("create baseline equivalence schema");
}

async fn apply_sql(pool: &PgPool, schema: &str, sql: &str, purpose: &str) {
    sqlx::query(sqlx::AssertSqlSafe(format!("SET search_path TO \"{schema}\"")))
        .execute(pool)
        .await
        .expect("set baseline equivalence search path");
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_string()))
        .execute(pool)
        .await
        .unwrap_or_else(|error| panic!("{purpose} failed: {error}"));
}

async fn columns(admin: &PgPool, schema: &str) -> Vec<String> {
    sqlx::query(
        "SELECT table_name, column_name, data_type, udt_name, character_maximum_length,
                is_nullable, column_default
         FROM information_schema.columns
         WHERE table_schema = $1
         ORDER BY table_name, column_name",
    )
    .bind(schema)
    .fetch_all(admin)
    .await
    .expect("read columns")
    .into_iter()
    .map(|row| {
        format!(
            "{}|{}|{}|{}|{:?}|{}|{:?}",
            row.get::<String, _>("table_name"),
            row.get::<String, _>("column_name"),
            row.get::<String, _>("data_type"),
            row.get::<String, _>("udt_name"),
            row.get::<Option<i32>, _>("character_maximum_length"),
            row.get::<String, _>("is_nullable"),
            row.get::<Option<String>, _>("column_default"),
        )
    })
    .collect()
}

async fn constraints(admin: &PgPool, schema: &str) -> Vec<String> {
    sqlx::query(
        "SELECT c.relname AS table_name, con.conname, con.contype::text AS kind,
                pg_get_constraintdef(con.oid) AS definition
         FROM pg_constraint AS con
         JOIN pg_class AS c ON c.oid = con.conrelid
         JOIN pg_namespace AS n ON n.oid = c.relnamespace
         WHERE n.nspname = $1
         ORDER BY c.relname, con.conname",
    )
    .bind(schema)
    .fetch_all(admin)
    .await
    .expect("read constraints")
    .into_iter()
    .map(|row| {
        let definition = row.get::<String, _>("definition");
        format!(
            "{}|{}|{}|{}",
            row.get::<String, _>("table_name"),
            row.get::<String, _>("conname"),
            row.get::<String, _>("kind"),
            definition.replace(schema, "<schema>"),
        )
    })
    .collect()
}

async fn indexes(admin: &PgPool, schema: &str) -> Vec<String> {
    sqlx::query(
        "SELECT tablename, indexname, indexdef
         FROM pg_indexes
         WHERE schemaname = $1
         ORDER BY tablename, indexname",
    )
    .bind(schema)
    .fetch_all(admin)
    .await
    .expect("read indexes")
    .into_iter()
    .map(|row| {
        let definition = row.get::<String, _>("indexdef");
        format!(
            "{}|{}|{}",
            row.get::<String, _>("tablename"),
            row.get::<String, _>("indexname"),
            definition.replace(schema, "<schema>"),
        )
    })
    .collect()
}

fn migration_files() -> Vec<PathBuf> {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../database/migrations/postgres");
    let mut files = std::fs::read_dir(directory)
        .expect("read migration directory")
        .map(|entry| entry.expect("migration entry").path())
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.ends_with(".up.sql"))
        })
        .collect::<Vec<_>>();
    files.sort();
    files
}

#[tokio::test]
async fn fresh_baseline_matches_the_upgraded_migration_chain_schema() {
    let Some(url) = postgres_url() else {
        return;
    };
    let admin = connect(&url).await;
    let stamp = format!(
        "{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    );
    let fresh = format!("plugins_fresh_{stamp}");
    let upgraded = format!("plugins_upgraded_{stamp}");
    create_schema(&admin, &fresh).await;
    create_schema(&admin, &upgraded).await;

    let pool = connect(&url).await;
    apply_sql(&pool, &fresh, FRESH_BASELINE, "apply fresh baseline").await;
    apply_sql(
        &pool,
        &upgraded,
        PRE_FOLD_BASELINE,
        "apply pre-fold baseline",
    )
    .await;
    for file in migration_files() {
        let name = file.file_name().expect("migration name").to_string_lossy();
        let sql = std::fs::read_to_string(&file).expect("read migration");
        apply_sql(&pool, &upgraded, &sql, &format!("apply {name}")).await;
    }

    let fresh_columns = columns(&admin, &fresh).await;
    let upgraded_columns = columns(&admin, &upgraded).await;
    assert_eq!(
        upgraded_columns, fresh_columns,
        "fresh baseline columns must match the upgraded migration chain"
    );

    let fresh_constraints = constraints(&admin, &fresh).await;
    let upgraded_constraints = constraints(&admin, &upgraded).await;
    assert_eq!(
        upgraded_constraints, fresh_constraints,
        "fresh baseline constraints must match the upgraded migration chain"
    );

    let fresh_indexes = indexes(&admin, &fresh).await;
    let upgraded_indexes = indexes(&admin, &upgraded).await;
    assert_eq!(
        upgraded_indexes, fresh_indexes,
        "fresh baseline indexes must match the upgraded migration chain"
    );

    pool.close().await;
    for schema in [&fresh, &upgraded] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP SCHEMA \"{schema}\" CASCADE"
        )))
        .execute(&admin)
        .await
        .expect("drop baseline equivalence schema");
    }
    admin.close().await;
}
