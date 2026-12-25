use sdkwork_utils_rust::CatalogViewFilter;

use sdkwork_plugins_contract::{
    PluginImplementationType, PluginInstallStatus, PluginInstallTarget, PluginLifecycleStatus,
    PluginMedia, PluginRecord, PluginVisibility,
};

use crate::{
    InMemoryPluginRepository, PluginsRepository, PluginsService, PluginsServiceError,
};

const TENANT: u64 = 7;
const ORGANIZATION: u64 = 3;
const OPERATOR: u64 = 11;

fn service() -> PluginsService<InMemoryPluginRepository> {
    PluginsService::new(InMemoryPluginRepository::new())
}

fn plugin_record(
    plugin_key: &str,
    organization_id: u64,
    visibility: PluginVisibility,
    lifecycle_status: PluginLifecycleStatus,
) -> PluginRecord {
    PluginRecord {
        id: 0,
        uuid: String::new(),
        organization_id,
        owner_user_id: OPERATOR,
        plugin_key: plugin_key.to_string(),
        name: format!("{plugin_key} name"),
        description: Some("Organization plugin".to_string()),
        name_locales: serde_json::json!({}),
        description_locales: serde_json::json!({}),
        icon_url: None,
        usage_count: 9,
        featured: true,
        featured_order: 2,
        featured_title_locales: serde_json::json!({}),
        featured_description_locales: serde_json::json!({}),
        featured_image_url: None,
        category_id: None,
        category_code: None,
        version_label: "1.0.0".to_string(),
        provider: None,
        implementation_type: PluginImplementationType::SdkworkNative,
        visibility,
        manifest: serde_json::json!({ "name": "Organization plugin" }),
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
        install_target: Some(PluginInstallTarget {
            kind: "registry".to_string(),
            spec: "@sdkwork/org-plugin@1.0.0".to_string(),
            package_name: Some("@sdkwork/org-plugin".to_string()),
            package_version: Some("1.0.0".to_string()),
            is_default: true,
        }),
        install_targets: vec![PluginInstallTarget {
            kind: "registry".to_string(),
            spec: "@sdkwork/org-plugin@1.0.0".to_string(),
            package_name: Some("@sdkwork/org-plugin".to_string()),
            package_version: Some("1.0.0".to_string()),
            is_default: true,
        }],
        media: vec![PluginMedia {
            kind: "icon".to_string(),
            url: "https://cdn.example.invalid/icon.png".to_string(),
            sort_order: 0,
        }],
        capabilities: vec!["network".to_string()],
        capability_red_lines: vec!["reads credentials".to_string()],
        install_status: PluginInstallStatus::Available,
        tags: vec!["ops".to_string()],
        allowed_role_codes: vec!["org_admin".to_string(), "builder".to_string()],
        lifecycle_status,
        version: 1,
        created_at: String::new(),
        updated_at: String::new(),
    }
}

async fn seed_repository(records: Vec<PluginRecord>) -> (PluginsService<InMemoryPluginRepository>, Vec<PluginRecord>) {
    let repository = InMemoryPluginRepository::new();
    let mut stored = Vec::with_capacity(records.len());
    for record in records {
        let created = PluginsRepository::create_plugin(&repository, TENANT, OPERATOR, record)
            .await
            .expect("seed plugin");
        stored.push(created);
    }
    (PluginsService::new(repository), stored)
}

#[tokio::test]
async fn tenant_login_cannot_publish_unpublish_or_list_publications() {
    let service = service();
    let filter = CatalogViewFilter::default();

    assert!(matches!(
        service
            .import_public_plugin(7, 0, 11, "public-plugin")
            .await,
        Err(PluginsServiceError::OrganizationScopeRequired(_))
    ));
    assert!(matches!(
        service
            .import_public_category(7, 0, 11, "productivity")
            .await,
        Err(PluginsServiceError::OrganizationScopeRequired(_))
    ));
    assert!(matches!(
        service
            .import_public_featured_shelf(7, 0, 11, "plugin", "featured-main")
            .await,
        Err(PluginsServiceError::OrganizationScopeRequired(_))
    ));
    assert!(matches!(
        service
            .publish_public_plugin(TENANT, 0, OPERATOR, "org-plugin")
            .await,
        Err(PluginsServiceError::OrganizationScopeRequired(_))
    ));
    assert!(matches!(
        service
            .unpublish_public_plugin(TENANT, 0, "org-plugin")
            .await,
        Err(PluginsServiceError::OrganizationScopeRequired(_))
    ));
    assert!(matches!(
        service
            .list_public_plugin_publications(TENANT, 0)
            .await,
        Err(PluginsServiceError::OrganizationScopeRequired(_))
    ));

    let (items, total) = service
        .list_public_plugins_page(7, &filter, None, 20, 0)
        .await
        .expect("public plugin page answers");
    assert!(items.is_empty() && total == 0);
    let (categories, category_total) = service
        .list_public_categories_page(7, &filter, None, None, 20, 0)
        .await
        .expect("public category page answers");
    assert!(categories.is_empty() && category_total == 0);
    let shelves = service
        .list_public_featured_shelves(7, "plugin")
        .await
        .expect("public shelf list answers");
    assert!(shelves.is_empty());
}

#[tokio::test]
async fn publish_clones_source_plugin_into_tenant_global_public_market_and_unpublish_removes_only_clone()
{
    let source_record = plugin_record(
        "org-plugin",
        ORGANIZATION,
        PluginVisibility::Organization,
        PluginLifecycleStatus::Active,
    );
    let (service, stored) = seed_repository(vec![source_record]).await;
    let source = stored[0].clone();

    let publication = service
        .publish_public_plugin(TENANT, ORGANIZATION, OPERATOR, "org-plugin")
        .await
        .expect("publish");
    assert_eq!(publication.source_id, source.id as u64);
    assert_eq!(publication.source_key, "org-plugin");
    assert_ne!(publication.public_id, 0);
    assert_ne!(publication.public_id, publication.source_id);

    let filter = CatalogViewFilter::default();
    let (public_items, total) = service
        .list_public_plugins_page(TENANT, &filter, None, 20, 0)
        .await
        .expect("public page");
    assert_eq!(total, 1);
    assert_eq!(public_items.len(), 1);
    let public = &public_items[0];
    assert_eq!(public.id, publication.public_id as i64);
    assert_eq!(public.organization_id, 0);
    assert_eq!(public.owner_user_id, OPERATOR);
    assert_eq!(public.plugin_key, "org-plugin");
    assert_eq!(public.visibility, PluginVisibility::Public);
    assert_eq!(public.lifecycle_status, PluginLifecycleStatus::Active);
    assert!(!public.featured);
    assert_eq!(public.featured_order, 0);
    assert_eq!(public.usage_count, 0);
    assert_eq!(public.version, 1);
    assert_eq!(public.install_targets, source.install_targets);
    assert_eq!(public.media, source.media);
    assert_eq!(public.capabilities, source.capabilities);
    assert_eq!(public.capability_red_lines, source.capability_red_lines);
    assert_eq!(public.allowed_role_codes, source.allowed_role_codes);

    let publications = service
        .list_public_plugin_publications(TENANT, ORGANIZATION)
        .await
        .expect("publications");
    assert_eq!(publications, vec![publication.clone()]);
    // The source row keeps its own scope and metadata while recording the link.
    let source_after = service
        .get_plugin(TENANT, ORGANIZATION, "org-plugin")
        .await
        .expect("source plugin");
    assert_eq!(source_after.id, source.id);
    assert_eq!(source_after.visibility, PluginVisibility::Organization);
    assert!(source_after.featured);

    // Republishing the same source conflicts.
    assert!(matches!(
        service
            .publish_public_plugin(TENANT, ORGANIZATION, OPERATOR, "org-plugin")
            .await,
        Err(PluginsServiceError::Conflict(_))
    ));

    service
        .unpublish_public_plugin(TENANT, ORGANIZATION, "org-plugin")
        .await
        .expect("unpublish");
    let (after_unpublish, total_after) = service
        .list_public_plugins_page(TENANT, &filter, None, 20, 0)
        .await
        .expect("public page after unpublish");
    assert!(after_unpublish.is_empty() && total_after == 0);
    assert!(service
        .list_public_plugin_publications(TENANT, ORGANIZATION)
        .await
        .expect("publications after unpublish")
        .is_empty());
    // Source remains intact and can be published again because the derived
    // public clone was hard-deleted.
    let source_still = service
        .get_plugin(TENANT, ORGANIZATION, "org-plugin")
        .await
        .expect("source remains");
    assert_eq!(source_still.id, source.id);
    let republished = service
        .publish_public_plugin(TENANT, ORGANIZATION, OPERATOR, "org-plugin")
        .await
        .expect("republish");
    assert_ne!(republished.public_id as i64, publication.public_id as i64);

    // Unpublishing a plugin that was never published is NotFound.
    assert!(matches!(
        service
            .unpublish_public_plugin(TENANT, ORGANIZATION, "missing-plugin")
            .await,
        Err(PluginsServiceError::NotFound(_))
    ));
}

#[tokio::test]
async fn publish_rejects_inactive_private_missing_and_key_collisions() {
    let draft = plugin_record(
        "draft-plugin",
        ORGANIZATION,
        PluginVisibility::Organization,
        PluginLifecycleStatus::Draft,
    );
    let private = plugin_record(
        "private-plugin",
        ORGANIZATION,
        PluginVisibility::Private,
        PluginLifecycleStatus::Active,
    );
    let shared = plugin_record(
        "shared-key",
        ORGANIZATION,
        PluginVisibility::Organization,
        PluginLifecycleStatus::Active,
    );
    let other_shared = plugin_record(
        "shared-key",
        ORGANIZATION + 1,
        PluginVisibility::Organization,
        PluginLifecycleStatus::Active,
    );
    let (service, _) = seed_repository(vec![draft, private, shared, other_shared]).await;

    assert!(matches!(
        service
            .publish_public_plugin(TENANT, ORGANIZATION, OPERATOR, "draft-plugin")
            .await,
        Err(PluginsServiceError::InvalidArgument(_))
    ));
    assert!(matches!(
        service
            .publish_public_plugin(TENANT, ORGANIZATION, OPERATOR, "private-plugin")
            .await,
        Err(PluginsServiceError::InvalidArgument(_))
    ));
    assert!(matches!(
        service
            .publish_public_plugin(TENANT, ORGANIZATION, OPERATOR, "missing-plugin")
            .await,
        Err(PluginsServiceError::NotFound(_))
    ));

    service
        .publish_public_plugin(TENANT, ORGANIZATION, OPERATOR, "shared-key")
        .await
        .expect("first publish");
    // Another organization publishing the same plugin key conflicts once the
    // tenant-global public row exists.
    assert!(matches!(
        service
            .publish_public_plugin(TENANT, ORGANIZATION + 1, OPERATOR, "shared-key")
            .await,
        Err(PluginsServiceError::Conflict(_))
    ));
}

#[tokio::test]
async fn publication_status_is_scoped_to_the_callers_organization() {
    let source = plugin_record(
        "org-plugin",
        ORGANIZATION,
        PluginVisibility::Organization,
        PluginLifecycleStatus::Active,
    );
    let (service, _) = seed_repository(vec![source]).await;
    let filter = CatalogViewFilter::default();

    service
        .publish_public_plugin(TENANT, ORGANIZATION, OPERATOR, "org-plugin")
        .await
        .expect("publish");

    let publications = service
        .list_public_plugin_publications(TENANT, ORGANIZATION)
        .await
        .expect("publications");
    assert_eq!(publications.len(), 1);
    assert_eq!(publications[0].source_key, "org-plugin");
    assert_eq!(
        service
            .list_public_plugin_publications(TENANT, ORGANIZATION + 1)
            .await
            .expect("other org publications")
            .len(),
        0
    );
    let (public_items, total) = service
        .list_public_plugins_page(TENANT, &filter, None, 20, 0)
        .await
        .expect("public page");
    assert_eq!(total, 1);
    assert_eq!(public_items.len(), 1);
    assert_eq!(public_items[0].organization_id, 0);
}
