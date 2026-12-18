use sdkwork_plugins_contract::{PluginImplementationType, PluginLifecycleStatus, PluginVisibility};

use crate::{
    CreatePluginCategoryCommand, CreatePluginCommand, InMemoryPluginRepository,
    MovePluginCategoryCommand, PluginCategoryMoveDirection, PluginsService, PluginsServiceError,
    UpdatePluginCategoryCommand,
};

const TENANT: u64 = 7;
const OPERATOR: u64 = 11;

fn service() -> PluginsService<InMemoryPluginRepository> {
    PluginsService::new(InMemoryPluginRepository::new())
}

fn create_command(category_code: &str, name: &str) -> CreatePluginCategoryCommand {
    CreatePluginCategoryCommand {
        category_code: category_code.to_string(),
        name: name.to_string(),
        description: None,
        name_locales: serde_json::json!({}),
        description_locales: serde_json::json!({}),
        sort_order: None,
        lifecycle_status: None,
        parent_id: None,
        icon_ref: None,
        tags: Vec::new(),
        attributes: std::collections::BTreeMap::new(),
    }
}

fn plugin_command(plugin_key: &str, category_code: Option<&str>) -> CreatePluginCommand {
    CreatePluginCommand {
        plugin_key: plugin_key.to_string(),
        name: "Demo Plugin".to_string(),
        description: None,
        name_locales: serde_json::json!({}),
        description_locales: serde_json::json!({}),
        icon_url: None,
        featured: false,
        featured_order: 0,
        featured_title_locales: serde_json::json!({}),
        featured_description_locales: serde_json::json!({}),
        featured_image_url: None,
        category_id: None,
        category_code: category_code.map(str::to_string),
        version_label: None,
        provider: None,
        implementation_type: PluginImplementationType::SdkworkNative,
        visibility: Some(PluginVisibility::Tenant),
        manifest: None,
        source: None,
        marketplace_metadata: None,
        tags: Vec::new(),
        allowed_role_codes: Vec::new(),
    }
}

#[tokio::test]
async fn create_category_appends_after_the_last_registry_row() {
    let service = service();
    let first = service
        .create_category(TENANT, 0, OPERATOR, create_command("official", "Official"))
        .await
        .expect("first category");
    let second = service
        .create_category(TENANT, 0, OPERATOR, create_command("tools", "Tools"))
        .await
        .expect("second category");

    assert_eq!(PluginLifecycleStatus::Active, first.lifecycle_status);
    assert_eq!(0, first.sort_order);
    // An omitted sortOrder appends instead of jumping to the front.
    assert_eq!(10, second.sort_order);
}

#[tokio::test]
async fn create_category_rejects_a_code_that_already_exists() {
    let service = service();
    service
        .create_category(TENANT, 0, OPERATOR, create_command("official", "Official"))
        .await
        .expect("first category");
    let error = service
        .create_category(TENANT, 0, OPERATOR, create_command("official", "Duplicate"))
        .await
        .expect_err("duplicate code must be rejected");
    assert!(matches!(error, PluginsServiceError::InvalidArgument(_)));
}

#[tokio::test]
async fn create_category_keeps_an_explicit_sort_order() {
    let service = service();
    let mut command = create_command("official", "Official");
    command.sort_order = Some(5);
    let created = service
        .create_category(TENANT, 0, OPERATOR, command)
        .await
        .expect("category");
    assert_eq!(5, created.sort_order);
}

#[tokio::test]
async fn update_category_applies_only_the_fields_it_carries() {
    let service = service();
    service
        .create_category(TENANT, 0, OPERATOR, create_command("official", "Official"))
        .await
        .expect("category");

    let updated = service
        .update_category(
            TENANT,
            0,
            OPERATOR,
            "official",
            UpdatePluginCategoryCommand {
                name: Some("Official Plugins".to_string()),
                sort_order: Some(30),
                ..UpdatePluginCategoryCommand::default()
            },
        )
        .await
        .expect("update");

    assert_eq!("Official Plugins", updated.name);
    assert_eq!("official", updated.category_code);
    assert_eq!(30, updated.sort_order);
    // The omitted fields keep the stored value.
    assert_eq!(PluginLifecycleStatus::Active, updated.lifecycle_status);
    assert_eq!(serde_json::json!({}), updated.name_locales);
}

#[tokio::test]
async fn update_category_can_disable_and_reenable_but_never_delete() {
    let service = service();
    service
        .create_category(TENANT, 0, OPERATOR, create_command("official", "Official"))
        .await
        .expect("category");

    let disabled = service
        .update_category(
            TENANT,
            0,
            OPERATOR,
            "official",
            UpdatePluginCategoryCommand {
                lifecycle_status: Some(PluginLifecycleStatus::Disabled),
                ..UpdatePluginCategoryCommand::default()
            },
        )
        .await
        .expect("disable");
    assert_eq!(PluginLifecycleStatus::Disabled, disabled.lifecycle_status);

    let reenabled = service
        .update_category(
            TENANT,
            0,
            OPERATOR,
            "official",
            UpdatePluginCategoryCommand {
                lifecycle_status: Some(PluginLifecycleStatus::Active),
                ..UpdatePluginCategoryCommand::default()
            },
        )
        .await
        .expect("enable");
    assert_eq!(PluginLifecycleStatus::Active, reenabled.lifecycle_status);

    // Soft deletion is the dedicated delete operation, never a write command.
    let error = service
        .update_category(
            TENANT,
            0,
            OPERATOR,
            "official",
            UpdatePluginCategoryCommand {
                lifecycle_status: Some(PluginLifecycleStatus::Deleted),
                ..UpdatePluginCategoryCommand::default()
            },
        )
        .await
        .expect_err("deleted is not a writable lifecycle");
    assert!(matches!(error, PluginsServiceError::InvalidArgument(_)));
}

#[tokio::test]
async fn delete_category_refuses_a_category_that_plugins_still_reference() {
    let service = service();
    service
        .create_category(TENANT, 0, OPERATOR, create_command("official", "Official"))
        .await
        .expect("category");
    service
        .create_plugin(
            TENANT,
            0,
            OPERATOR,
            plugin_command("demo-plugin", Some("official")),
        )
        .await
        .expect("plugin");

    let error = service
        .delete_category(TENANT, 0, OPERATOR, "official")
        .await
        .expect_err("a referenced category must not be deleted");
    assert!(matches!(error, PluginsServiceError::InvalidArgument(_)));
    assert!(service.get_category(TENANT, 0, "official").await.is_ok());
}

/// A TENANT login (organization_id = 0) binds only the tenant-global bucket.
/// A plugin owned by organization 3 is outside that scope, so it neither is
/// counted as a reference nor is it visible to the tenant-level category guard.
#[tokio::test]
async fn tenant_level_category_delete_ignores_other_organization_plugins() {
    let service = service();
    service
        .create_category(TENANT, 0, OPERATOR, create_command("official", "Official"))
        .await
        .expect("category");
    service
        .create_plugin(
            TENANT,
            3,
            OPERATOR,
            plugin_command("other-org-plugin", Some("official")),
        )
        .await
        .expect("plugin");

    let deleted = service
        .delete_category(TENANT, 0, OPERATOR, "official")
        .await
        .expect("the tenant-global category is not referenced inside scope 0");
    assert_eq!(PluginLifecycleStatus::Deleted, deleted.lifecycle_status);
}

#[tokio::test]
async fn delete_category_soft_deletes_an_unreferenced_category() {
    let service = service();
    service
        .create_category(TENANT, 0, OPERATOR, create_command("official", "Official"))
        .await
        .expect("category");

    let deleted = service
        .delete_category(TENANT, 0, OPERATOR, "official")
        .await
        .expect("delete");
    assert_eq!(PluginLifecycleStatus::Deleted, deleted.lifecycle_status);
    assert!(matches!(
        service.get_category(TENANT, 0, "official").await,
        Err(PluginsServiceError::NotFound(_))
    ));
}

#[tokio::test]
async fn move_category_swaps_neighbours_and_renumbers_the_registry() {
    let service = service();
    for (code, name) in [
        ("official", "Official"),
        ("tools", "Tools"),
        ("data", "Data"),
    ] {
        service
            .create_category(TENANT, 0, OPERATOR, create_command(code, name))
            .await
            .expect("category");
    }

    service
        .move_category(
            TENANT,
            0,
            OPERATOR,
            "data",
            MovePluginCategoryCommand {
                direction: PluginCategoryMoveDirection::Up,
            },
        )
        .await
        .expect("move up");

    let categories = service.list_categories(TENANT, 0).await.expect("list");
    let codes = categories
        .iter()
        .map(|record| record.category_code.as_str())
        .collect::<Vec<_>>();
    assert_eq!(vec!["official", "data", "tools"], codes);
    // The whole registry is renumbered with room to insert between rows.
    assert_eq!(
        vec![0, 10, 20],
        categories
            .iter()
            .map(|record| record.sort_order)
            .collect::<Vec<_>>()
    );
}

#[tokio::test]
async fn move_category_rejects_moves_past_the_registry_edges() {
    let service = service();
    for (code, name) in [("official", "Official"), ("tools", "Tools")] {
        service
            .create_category(TENANT, 0, OPERATOR, create_command(code, name))
            .await
            .expect("category");
    }

    let first = service
        .move_category(
            TENANT,
            0,
            OPERATOR,
            "official",
            MovePluginCategoryCommand {
                direction: PluginCategoryMoveDirection::Up,
            },
        )
        .await
        .expect_err("already first");
    assert!(matches!(first, PluginsServiceError::InvalidArgument(_)));

    let last = service
        .move_category(
            TENANT,
            0,
            OPERATOR,
            "tools",
            MovePluginCategoryCommand {
                direction: PluginCategoryMoveDirection::Down,
            },
        )
        .await
        .expect_err("already last");
    assert!(matches!(last, PluginsServiceError::InvalidArgument(_)));

    let missing = service
        .move_category(
            TENANT,
            0,
            OPERATOR,
            "missing",
            MovePluginCategoryCommand {
                direction: PluginCategoryMoveDirection::Down,
            },
        )
        .await
        .expect_err("unknown category");
    assert!(matches!(missing, PluginsServiceError::NotFound(_)));
}

#[tokio::test]
async fn create_category_normalizes_tags_and_attributes() {
    let service = service();
    let mut command = create_command("tools", "Tools");
    command.tags = vec![
        " Tools ".to_string(),
        "tools".to_string(),
        "Data".to_string(),
        String::new(),
    ];
    command
        .attributes
        .insert(" Owner ".to_string(), " Platform ".to_string());
    command
        .attributes
        .insert("  ".to_string(), "ignored".to_string());

    let created = service
        .create_category(TENANT, 0, OPERATOR, command)
        .await
        .expect("category");

    assert_eq!(vec!["Tools".to_string(), "Data".to_string()], created.tags);
    assert_eq!(1, created.attributes.len());
    assert_eq!(
        Some("Platform"),
        created.attributes.get("Owner").map(String::as_str)
    );
}

#[tokio::test]
async fn create_category_rejects_a_cycle_and_excessive_depth() {
    let service = service();
    let root = service
        .create_category(TENANT, 0, OPERATOR, create_command("root", "Root"))
        .await
        .expect("root");
    let mut child_command = create_command("child", "Child");
    child_command.parent_id = Some(root.id);
    let child = service
        .create_category(TENANT, 0, OPERATOR, child_command)
        .await
        .expect("child");

    // Moving the root under its own child would create a cycle.
    let cycle = service
        .update_category(
            TENANT,
            0,
            OPERATOR,
            "root",
            UpdatePluginCategoryCommand {
                parent_id: Some(child.id),
                ..UpdatePluginCategoryCommand::default()
            },
        )
        .await
        .expect_err("cycle");
    assert!(matches!(cycle, PluginsServiceError::InvalidArgument(_)));

    // A child under the deepest allowed level would exceed the depth cap.
    let mut parent_id = root.id;
    for level in 2..=crate::validation::MAX_CATEGORY_DEPTH {
        let code = format!("level-{level}");
        let mut command = create_command(&code, &code);
        command.parent_id = Some(parent_id);
        let created = service
            .create_category(TENANT, 0, OPERATOR, command)
            .await
            .expect("nested category");
        parent_id = created.id;
    }
    let mut too_deep = create_command("too-deep", "Too Deep");
    too_deep.parent_id = Some(parent_id);
    let error = service
        .create_category(TENANT, 0, OPERATOR, too_deep)
        .await
        .expect_err("depth cap");
    assert!(matches!(error, PluginsServiceError::InvalidArgument(_)));
}

#[tokio::test]
async fn move_category_reorders_only_its_sibling_group() {
    let service = service();
    let root = service
        .create_category(TENANT, 0, OPERATOR, create_command("root", "Root"))
        .await
        .expect("root");
    for (code, name) in [("child-b", "B"), ("child-c", "C")] {
        let mut command = create_command(code, name);
        command.parent_id = Some(root.id);
        service
            .create_category(TENANT, 0, OPERATOR, command)
            .await
            .expect("child");
    }
    let sibling_root = service
        .create_category(TENANT, 0, OPERATOR, create_command("other-root", "Other"))
        .await
        .expect("other root");

    service
        .move_category(
            TENANT,
            0,
            OPERATOR,
            "child-c",
            MovePluginCategoryCommand {
                direction: PluginCategoryMoveDirection::Up,
            },
        )
        .await
        .expect("move child up");

    let categories = service.list_categories(TENANT, 0).await.expect("list");
    let children = categories
        .iter()
        .filter(|record| record.parent_id == root.id)
        .map(|record| (record.category_code.as_str(), record.sort_order))
        .collect::<Vec<_>>();
    assert_eq!(vec![("child-c", 0), ("child-b", 10)], children);
    let untouched = categories
        .iter()
        .find(|record| record.category_code == "other-root")
        .expect("other root");
    assert_eq!(sibling_root.sort_order, untouched.sort_order);
}

#[tokio::test]
async fn categories_with_the_same_code_are_isolated_per_organization() {
    let service = service();
    let first = service
        .create_category(TENANT, 1, OPERATOR, create_command("official", "Org One"))
        .await
        .expect("organization one category");
    assert_eq!(first.organization_id, 1);
    let second = service
        .create_category(TENANT, 2, OPERATOR, create_command("official", "Org Two"))
        .await
        .expect("organization two may reuse the code");
    assert_eq!(second.organization_id, 2);
    assert_ne!(first.id, second.id);

    let one = service
        .list_categories(TENANT, 1)
        .await
        .expect("organization one taxonomy");
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].organization_id, 1);
    assert_eq!(one[0].name, "Org One");

    let two = service
        .list_categories(TENANT, 2)
        .await
        .expect("organization two taxonomy");
    assert_eq!(two.len(), 1);
    assert_eq!(two[0].name, "Org Two");

    assert!(matches!(
        service.get_category(TENANT, 3, "official").await,
        Err(PluginsServiceError::NotFound(_))
    ));
}
