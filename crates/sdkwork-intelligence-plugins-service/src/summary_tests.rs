use sdkwork_plugins_contract::{PluginImplementationType, PluginLifecycleStatus, PluginVisibility};
use sdkwork_utils_rust::CatalogViewFilter;

use crate::{CreatePluginCommand, InMemoryPluginRepository, PluginsService, UpdatePluginCommand};

const TENANT: u64 = 7;
const OPERATOR: u64 = 11;

fn service() -> PluginsService<InMemoryPluginRepository> {
    PluginsService::new(InMemoryPluginRepository::new())
}

fn plugin_command(
    plugin_key: &str,
    name: &str,
    category_code: &str,
    roles: &[&str],
    featured: bool,
) -> CreatePluginCommand {
    CreatePluginCommand {
        plugin_key: plugin_key.to_string(),
        name: name.to_string(),
        description: None,
        name_locales: serde_json::json!({}),
        description_locales: serde_json::json!({}),
        icon_url: None,
        featured,
        featured_order: 0,
        featured_title_locales: serde_json::json!({}),
        featured_description_locales: serde_json::json!({}),
        featured_image_url: None,
        category_id: None,
        category_code: Some(category_code.to_string()),
        version_label: None,
        provider: None,
        implementation_type: PluginImplementationType::SdkworkNative,
        visibility: Some(PluginVisibility::Tenant),
        manifest: None,
        source: None,
        marketplace_metadata: None,
        tags: Vec::new(),
        allowed_role_codes: roles.iter().map(|role| role.to_string()).collect(),
    }
}

async fn add_plugin(
    service: &PluginsService<InMemoryPluginRepository>,
    tenant_id: u64,
    organization_id: u64,
    command: CreatePluginCommand,
    lifecycle_status: PluginLifecycleStatus,
) {
    let plugin_key = command.plugin_key.clone();
    service
        .create_plugin(tenant_id, organization_id, OPERATOR, command)
        .await
        .expect("create plugin");
    if lifecycle_status != PluginLifecycleStatus::Active {
        service
            .update_plugin(
                tenant_id,
                organization_id,
                OPERATOR,
                &plugin_key,
                UpdatePluginCommand {
                    lifecycle_status: Some(lifecycle_status),
                    ..Default::default()
                },
            )
            .await
            .expect("update plugin lifecycle");
    }
}

async fn assert_summary_and_list_total(
    service: &PluginsService<InMemoryPluginRepository>,
    category_code: Option<&str>,
    role_codes: Option<&str>,
    keyword: Option<&str>,
    lifecycle_status: Option<PluginLifecycleStatus>,
    expected: (i64, i64, i64, i64),
) {
    let filter = CatalogViewFilter::from_query(category_code, role_codes);
    let summary = service
        .summarize_plugins(TENANT, 0, &filter, keyword, lifecycle_status)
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
        "category={category_code:?} roles={role_codes:?} keyword={keyword:?} lifecycle={lifecycle_status:?}"
    );
    let (_, list_total) = service
        .list_plugins_page(TENANT, 0, &filter, keyword, lifecycle_status, 20, 0)
        .await
        .expect("list plugin page");
    assert_eq!(
        list_total, summary.total,
        "the summary total must equal the list total for the same filters"
    );
}

/// The aggregate covers every matching row, not just the requested page. The
/// list page holds five rows while the summary counts all 29 live plugins.
#[tokio::test]
async fn summary_aggregates_across_multiple_rows_and_pages() {
    let service = service();
    for index in 0..25 {
        add_plugin(
            &service,
            TENANT,
            0,
            plugin_command(
                &format!("active-{index:02}"),
                &format!("Active Plugin {index}"),
                "tools",
                &[],
                index % 6 == 0,
            ),
            PluginLifecycleStatus::Active,
        )
        .await;
    }
    for index in 0..3 {
        add_plugin(
            &service,
            TENANT,
            0,
            plugin_command(
                &format!("draft-{index:02}"),
                &format!("Draft Plugin {index}"),
                "tools",
                &[],
                index == 0,
            ),
            PluginLifecycleStatus::Draft,
        )
        .await;
    }
    add_plugin(
        &service,
        TENANT,
        0,
        plugin_command("disabled-00", "Disabled Plugin", "tools", &[], false),
        PluginLifecycleStatus::Disabled,
    )
    .await;

    let (items, list_total) = service
        .list_plugins_page(TENANT, 0, &CatalogViewFilter::all_data(), None, None, 5, 0)
        .await
        .expect("list first page");
    assert_eq!(items.len(), 5, "one page cannot hold the whole inventory");
    assert_eq!(list_total, 29);

    let summary = service
        .summarize_plugins(TENANT, 0, &CatalogViewFilter::all_data(), None, None)
        .await
        .expect("summarize plugins");
    assert_eq!(summary.total, 29);
    assert_eq!(summary.active, 25);
    assert_eq!(summary.draft, 3);
    assert_eq!(summary.featured, 5 + 1);
    assert_eq!(summary.total, list_total);
}

/// The summary applies the same keyword, category, role and lifecycle filters
/// as the list operation, across every matching row.
#[tokio::test]
async fn summary_applies_keyword_category_role_and_lifecycle_filters() {
    let service = service();
    add_plugin(
        &service,
        TENANT,
        0,
        plugin_command(
            "alpha-image",
            "Alpha Image",
            "image-processing",
            &["org_admin"],
            true,
        ),
        PluginLifecycleStatus::Active,
    )
    .await;
    add_plugin(
        &service,
        TENANT,
        0,
        plugin_command(
            "alpha-image-two",
            "Alpha Image Two",
            "image-processing",
            &["org_admin"],
            false,
        ),
        PluginLifecycleStatus::Active,
    )
    .await;
    add_plugin(
        &service,
        TENANT,
        0,
        plugin_command(
            "beta-image",
            "Beta Image",
            "image-processing",
            &["org_finance"],
            true,
        ),
        PluginLifecycleStatus::Active,
    )
    .await;
    add_plugin(
        &service,
        TENANT,
        0,
        plugin_command("alpha-audio", "Alpha Audio", "audio", &["org_admin"], false),
        PluginLifecycleStatus::Active,
    )
    .await;
    add_plugin(
        &service,
        TENANT,
        0,
        plugin_command(
            "alpha-draft-image",
            "Alpha Draft Image",
            "image-processing",
            &["org_admin"],
            false,
        ),
        PluginLifecycleStatus::Draft,
    )
    .await;
    add_plugin(
        &service,
        TENANT,
        0,
        plugin_command(
            "beta-draft-audio",
            "Beta Draft Audio",
            "audio",
            &["org_finance"],
            true,
        ),
        PluginLifecycleStatus::Draft,
    )
    .await;
    add_plugin(
        &service,
        TENANT,
        0,
        plugin_command(
            "alpha-open-image",
            "Alpha Open Image",
            "image-processing",
            &[],
            false,
        ),
        PluginLifecycleStatus::Active,
    )
    .await;

    assert_summary_and_list_total(&service, None, None, None, None, (7, 5, 2, 3)).await;
    assert_summary_and_list_total(&service, None, None, Some("alpha"), None, (5, 4, 1, 1)).await;
    assert_summary_and_list_total(
        &service,
        Some("image-processing"),
        None,
        None,
        None,
        (5, 4, 1, 2),
    )
    .await;
    assert_summary_and_list_total(&service, None, Some("org_admin"), None, None, (5, 4, 1, 1))
        .await;
    assert_summary_and_list_total(
        &service,
        None,
        None,
        None,
        Some(PluginLifecycleStatus::Active),
        (5, 5, 0, 2),
    )
    .await;
    assert_summary_and_list_total(
        &service,
        None,
        None,
        None,
        Some(PluginLifecycleStatus::Draft),
        (2, 0, 2, 1),
    )
    .await;
    assert_summary_and_list_total(
        &service,
        Some("image-processing"),
        Some("org_admin"),
        Some("ALPHA"),
        None,
        (4, 3, 1, 1),
    )
    .await;
}

/// A TENANT login resolves to organization `0` and sees only tenant-global
/// rows; an ORGANIZATION login sees only its own organization. Neither widens
/// to another organization or to every organization.
#[tokio::test]
async fn summary_binds_tenant_and_organization_scope_exactly() {
    let service = service();
    add_plugin(
        &service,
        TENANT,
        0,
        plugin_command("scope-7-0-a", "Scope 7/0 A", "tools", &[], true),
        PluginLifecycleStatus::Active,
    )
    .await;
    add_plugin(
        &service,
        TENANT,
        0,
        plugin_command("scope-7-0-b", "Scope 7/0 B", "tools", &[], false),
        PluginLifecycleStatus::Active,
    )
    .await;
    add_plugin(
        &service,
        TENANT,
        0,
        plugin_command("scope-7-0-c", "Scope 7/0 C", "tools", &[], false),
        PluginLifecycleStatus::Draft,
    )
    .await;
    for index in 0..4 {
        add_plugin(
            &service,
            TENANT,
            3,
            plugin_command(
                &format!("scope-7-3-active-{index}"),
                &format!("Scope 7/3 Active {index}"),
                "tools",
                &[],
                index < 2,
            ),
            PluginLifecycleStatus::Active,
        )
        .await;
    }
    for index in 0..2 {
        add_plugin(
            &service,
            TENANT,
            3,
            plugin_command(
                &format!("scope-7-3-draft-{index}"),
                &format!("Scope 7/3 Draft {index}"),
                "tools",
                &[],
                index == 0,
            ),
            PluginLifecycleStatus::Draft,
        )
        .await;
    }
    for index in 0..3 {
        add_plugin(
            &service,
            8,
            0,
            plugin_command(
                &format!("scope-8-0-active-{index}"),
                &format!("Scope 8/0 Active {index}"),
                "tools",
                &[],
                index == 0,
            ),
            PluginLifecycleStatus::Active,
        )
        .await;
    }

    let filter = CatalogViewFilter::all_data();
    let tenant_global = service
        .summarize_plugins(TENANT, 0, &filter, None, None)
        .await
        .expect("tenant-global summary");
    assert_eq!(
        (
            tenant_global.total,
            tenant_global.active,
            tenant_global.draft,
            tenant_global.featured
        ),
        (3, 2, 1, 1)
    );
    let (_, list_total) = service
        .list_plugins_page(TENANT, 0, &filter, None, None, 1, 0)
        .await
        .expect("tenant-global list page");
    assert_eq!(list_total, tenant_global.total);

    let organization = service
        .summarize_plugins(TENANT, 3, &filter, None, None)
        .await
        .expect("organization summary");
    assert_eq!(
        (
            organization.total,
            organization.active,
            organization.draft,
            organization.featured
        ),
        (6, 4, 2, 3)
    );
    let (_, list_total) = service
        .list_plugins_page(TENANT, 3, &filter, None, None, 1, 0)
        .await
        .expect("organization list page");
    assert_eq!(list_total, organization.total);

    let other_tenant = service
        .summarize_plugins(8, 0, &filter, None, None)
        .await
        .expect("other tenant summary");
    assert_eq!(
        (
            other_tenant.total,
            other_tenant.active,
            other_tenant.draft,
            other_tenant.featured
        ),
        (3, 3, 0, 1)
    );
    let empty = service
        .summarize_plugins(TENANT, 99, &filter, None, None)
        .await
        .expect("out-of-scope organization summary");
    assert_eq!(
        (empty.total, empty.active, empty.draft, empty.featured),
        (0, 0, 0, 0)
    );
    let empty_tenant = service
        .summarize_plugins(9, 0, &filter, None, None)
        .await
        .expect("out-of-scope tenant summary");
    assert_eq!(
        (
            empty_tenant.total,
            empty_tenant.active,
            empty_tenant.draft,
            empty_tenant.featured
        ),
        (0, 0, 0, 0)
    );
}

/// A soft-deleted plugin no longer counts anywhere in the summary.
#[tokio::test]
async fn summary_ignores_soft_deleted_plugins() {
    let service = service();
    for key in ["deleted-a", "deleted-b", "deleted-c"] {
        add_plugin(
            &service,
            TENANT,
            0,
            plugin_command(key, key, "tools", &[], key == "deleted-a"),
            PluginLifecycleStatus::Active,
        )
        .await;
    }
    service
        .delete_plugin(TENANT, 0, "deleted-b")
        .await
        .expect("delete plugin");
    let summary = service
        .summarize_plugins(TENANT, 0, &CatalogViewFilter::all_data(), None, None)
        .await
        .expect("summarize plugins");
    assert_eq!(
        (
            summary.total,
            summary.active,
            summary.draft,
            summary.featured
        ),
        (2, 2, 0, 1)
    );
}
