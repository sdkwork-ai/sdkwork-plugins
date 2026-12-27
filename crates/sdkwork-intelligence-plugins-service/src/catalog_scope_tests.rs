use sdkwork_plugins_contract::{
    PluginImplementationType, PluginInstallStatus, PluginLifecycleStatus, PluginRecord,
    PluginVisibility,
};
use sdkwork_utils_rust::data_visibility::{VisibilityFilter, VisibilityPolicy, VisibilityViewer};
use sdkwork_utils_rust::CatalogViewFilter;

use crate::{
    CreatePluginCategoryCommand, FeaturedShelfMemberCommand, InMemoryPluginRepository,
    PluginsRepository, PluginsService, UpsertFeaturedShelfCommand,
};

const TENANT: u64 = 7;
const ORGANIZATION: u64 = 5;
const OTHER_ORGANIZATION: u64 = 6;
const OPERATOR: u64 = 11;

fn service() -> PluginsService<InMemoryPluginRepository> {
    PluginsService::new(InMemoryPluginRepository::new())
}

fn open_visibility() -> VisibilityFilter {
    VisibilityFilter::new(&VisibilityPolicy::all_roles(), VisibilityViewer::default())
}

fn plugin_record(
    plugin_key: &str,
    organization_id: u64,
    visibility: PluginVisibility,
    owner_user_id: u64,
) -> PluginRecord {
    PluginRecord {
        id: 0,
        uuid: String::new(),
        organization_id,
        owner_user_id,
        plugin_key: plugin_key.to_string(),
        name: format!("{plugin_key}@{organization_id}"),
        description: None,
        name_locales: serde_json::json!({}),
        description_locales: serde_json::json!({}),
        icon_url: None,
        usage_count: 0,
        featured: false,
        featured_order: 0,
        featured_title_locales: serde_json::json!({}),
        featured_description_locales: serde_json::json!({}),
        featured_image_url: None,
        category_id: None,
        category_code: None,
        version_label: "1.0.0".to_string(),
        provider: None,
        implementation_type: PluginImplementationType::SdkworkNative,
        visibility,
        manifest: serde_json::json!({}),
        source: None,
        marketplace_metadata: None,
        catalog_provider: "sdkwork".to_string(),
        catalog_url: None,
        catalog_page_url: None,
        owner_login: None,
        npm_package: None,
        tarball_url: None,
        repository_url: None,
        repository_path: None,
        repository_ref: None,
        registry_version: None,
        added_on: None,
        stars_count: 0,
        stars_checked_at: None,
        downloads_count: 0,
        downloads_start: None,
        downloads_end: None,
        downloads_checked_at: None,
        is_deprecated: false,
        replaced_by_catalog_url: None,
        catalog_revision: None,
        install_target: None,
        install_targets: Vec::new(),
        media: Vec::new(),
        capabilities: Vec::new(),
        capability_red_lines: Vec::new(),
        install_status: PluginInstallStatus::Available,
        tags: Vec::new(),
        allowed_role_codes: Vec::new(),
        lifecycle_status: PluginLifecycleStatus::Active,
        version: 1,
        created_at: String::new(),
        updated_at: String::new(),
    }
}

fn category_command(code: &str, name: &str) -> CreatePluginCategoryCommand {
    CreatePluginCategoryCommand {
        category_code: code.to_string(),
        name: name.to_string(),
        description: None,
        name_locales: serde_json::json!({}),
        description_locales: serde_json::json!({}),
        sort_order: Some(10),
        lifecycle_status: None,
        parent_id: None,
        icon_ref: None,
        tags: Vec::new(),
        attributes: std::collections::BTreeMap::new(),
    }
}

fn shelf_command(code: &str, visibility: &str) -> UpsertFeaturedShelfCommand {
    UpsertFeaturedShelfCommand {
        scope: "plugin".to_string(),
        shelf_code: code.to_string(),
        kind: "item".to_string(),
        title: format!("Shelf {code}"),
        description: None,
        title_locales: serde_json::json!({}),
        description_locales: serde_json::json!({}),
        artwork_url: None,
        sort_order: 10,
        visibility: Some(visibility.to_string()),
        allowed_role_codes: Vec::new(),
        members: vec![FeaturedShelfMemberCommand {
            item_key: "demo".to_string(),
            sort_order: 0,
            install_with_collection: true,
            display_name: Some("Demo".to_string()),
            display_description: None,
        }],
    }
}

async fn seed_plugin(repository: &InMemoryPluginRepository, record: PluginRecord) {
    PluginsRepository::create_plugin(repository, TENANT, OPERATOR, record)
        .await
        .expect("seed plugin");
}

#[tokio::test]
async fn plugin_catalog_combines_tenant_global_with_callers_organization_only() {
    let repository = InMemoryPluginRepository::new();
    seed_plugin(
        &repository,
        plugin_record("global", 0, PluginVisibility::Public, 0),
    )
    .await;
    seed_plugin(
        &repository,
        plugin_record("global", ORGANIZATION, PluginVisibility::Organization, 0),
    )
    .await;
    seed_plugin(
        &repository,
        plugin_record("org-only", ORGANIZATION, PluginVisibility::Organization, 0),
    )
    .await;
    seed_plugin(
        &repository,
        plugin_record("foreign", OTHER_ORGANIZATION, PluginVisibility::Public, 0),
    )
    .await;
    seed_plugin(
        &repository,
        plugin_record("private-elsewhere", 0, PluginVisibility::Private, 99),
    )
    .await;
    let service = PluginsService::new(repository);

    let tenant = service
        .list_catalog_plugins(TENANT, 0, OPERATOR, &open_visibility())
        .await
        .expect("tenant catalog");
    assert_eq!(
        tenant
            .iter()
            .map(|record| (record.plugin_key.as_str(), record.organization_id))
            .collect::<Vec<_>>(),
        vec![("global", 0)],
        "a TENANT login reads only the tenant-global bucket"
    );

    let organization = service
        .list_catalog_plugins(TENANT, ORGANIZATION, OPERATOR, &open_visibility())
        .await
        .expect("organization catalog");
    let mut keys = organization
        .iter()
        .map(|record| (record.plugin_key.as_str(), record.organization_id))
        .collect::<Vec<_>>();
    keys.sort_unstable();
    assert_eq!(
        keys,
        vec![("global", ORGANIZATION), ("org-only", ORGANIZATION)],
        "an ORGANIZATION login sees its own rows plus non-shadowed tenant-global rows"
    );

    let tenant_item = service
        .get_catalog_plugin_for_viewer(TENANT, 0, OPERATOR, "global", &open_visibility())
        .await
        .expect("tenant lookup")
        .expect("tenant-global plugin");
    assert_eq!(tenant_item.organization_id, 0);
    let organization_item = service
        .get_catalog_plugin_for_viewer(TENANT, ORGANIZATION, OPERATOR, "global", &open_visibility())
        .await
        .expect("organization lookup")
        .expect("organization plugin");
    assert_eq!(
        organization_item.organization_id, ORGANIZATION,
        "the organization row shadows the tenant-global row with the same key"
    );
    assert!(service
        .get_catalog_plugin_for_viewer(
            TENANT,
            ORGANIZATION,
            OPERATOR,
            "foreign",
            &open_visibility(),
        )
        .await
        .expect("foreign lookup")
        .is_none());
}

#[tokio::test]
async fn catalog_categories_combine_tenant_global_and_organization_with_shadowing() {
    let service = service();
    for (organization, code, name) in [
        (0, "global-only", "Global Only"),
        (0, "shared", "Global Shared"),
        (ORGANIZATION, "org-only", "Org Only"),
        (ORGANIZATION, "shared", "Org Shared"),
        (OTHER_ORGANIZATION, "foreign", "Foreign"),
    ] {
        service
            .create_category(TENANT, organization, OPERATOR, category_command(code, name))
            .await
            .expect("seed category");
    }

    let tenant = service
        .list_catalog_categories(TENANT, 0)
        .await
        .expect("tenant categories");
    assert_eq!(
        tenant
            .iter()
            .map(|record| (record.category_code.as_str(), record.organization_id))
            .collect::<Vec<_>>(),
        vec![("global-only", 0), ("shared", 0)]
    );

    let organization = service
        .list_catalog_categories(TENANT, ORGANIZATION)
        .await
        .expect("organization categories");
    assert_eq!(
        organization
            .iter()
            .map(|record| (record.category_code.as_str(), record.organization_id))
            .collect::<Vec<_>>(),
        vec![
            ("global-only", 0),
            ("org-only", ORGANIZATION),
            ("shared", ORGANIZATION)
        ]
    );

    let (page, total) = service
        .list_catalog_categories_page(
            TENANT,
            ORGANIZATION,
            &CatalogViewFilter::all_data(),
            None,
            10,
            0,
        )
        .await
        .expect("organization category page");
    assert_eq!(total, 3);
    assert_eq!(page.len(), 3);
}

#[tokio::test]
async fn catalog_featured_shelves_combine_tenant_global_public_with_organization() {
    let service = service();
    for (organization, code, visibility) in [
        (0, "global-only", "public"),
        (0, "shared", "public"),
        (0, "private-global", "private"),
        (ORGANIZATION, "org-only", "organization"),
        (ORGANIZATION, "shared", "organization"),
        (OTHER_ORGANIZATION, "foreign", "public"),
    ] {
        service
            .upsert_featured_shelf(
                TENANT,
                organization,
                OPERATOR,
                &shelf_command(code, visibility),
            )
            .await
            .expect("seed shelf");
    }

    let tenant = service
        .list_featured_shelves_with_access(TENANT, 0, "plugin")
        .await
        .expect("tenant shelves");
    let mut tenant_keys = tenant
        .iter()
        .map(|record| (record.shelf.shelf_code.as_str(), record.organization_id))
        .collect::<Vec<_>>();
    tenant_keys.sort_unstable();
    assert_eq!(
        tenant_keys,
        vec![("global-only", 0), ("private-global", 0), ("shared", 0)]
    );

    let organization = service
        .list_featured_shelves_with_access(TENANT, ORGANIZATION, "plugin")
        .await
        .expect("organization shelves");
    let mut organization_keys = organization
        .iter()
        .map(|record| (record.shelf.shelf_code.as_str(), record.organization_id))
        .collect::<Vec<_>>();
    organization_keys.sort_unstable();
    assert_eq!(
        organization_keys,
        vec![
            ("global-only", 0),
            ("org-only", ORGANIZATION),
            ("shared", ORGANIZATION)
        ],
        "organization shelves fall back to public tenant-global shelves only"
    );

    let admin = service
        .list_featured_shelves(TENANT, ORGANIZATION, "plugin")
        .await
        .expect("admin shelves");
    let mut admin_codes = admin
        .iter()
        .map(|record| record.shelf_code.as_str())
        .collect::<Vec<_>>();
    admin_codes.sort_unstable();
    assert_eq!(admin_codes, vec!["org-only", "shared"]);
}
