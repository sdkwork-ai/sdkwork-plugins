use sdkwork_utils_rust::CatalogViewFilter;

use crate::{InMemoryPluginRepository, PluginsService, PluginsServiceError};

fn service() -> PluginsService<InMemoryPluginRepository> {
    PluginsService::new(InMemoryPluginRepository::new())
}

#[tokio::test]
async fn tenant_login_cannot_import_public_plugins_categories_or_shelves() {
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
