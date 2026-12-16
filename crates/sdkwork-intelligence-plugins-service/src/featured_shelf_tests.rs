use crate::{
    FeaturedShelfMemberCommand, InMemoryPluginRepository, PluginsRepository, PluginsService,
    UpsertFeaturedShelfCommand,
};

fn command(kind: &str, members: &[&str]) -> UpsertFeaturedShelfCommand {
    UpsertFeaturedShelfCommand {
        scope: "plugin".to_string(),
        shelf_code: "editor-picks".to_string(),
        kind: kind.to_string(),
        title: "编辑器精选".to_string(),
        description: Some("三件套".to_string()),
        title_locales: serde_json::json!({ "zh-CN": "编辑器精选" }),
        description_locales: serde_json::json!({}),
        artwork_url: None,
        sort_order: 10,
        visibility: Some("public".to_string()),
        allowed_role_codes: Vec::new(),
        members: members
            .iter()
            .enumerate()
            .map(|(index, key)| FeaturedShelfMemberCommand {
                item_key: (*key).to_string(),
                sort_order: index as i32 * 10,
                install_with_collection: true,
                display_name: Some((*key).to_string()),
                display_description: None,
            })
            .collect(),
    }
}

fn service() -> PluginsService<InMemoryPluginRepository> {
    PluginsService::new(InMemoryPluginRepository::default())
}

#[tokio::test]
async fn placing_a_collection_makes_it_readable_in_its_scope() {
    let service = service();
    let placed = service
        .upsert_featured_shelf(7, 0, 1, &command("collection", &["alpha", "beta"]))
        .await
        .expect("place the shelf");
    assert_eq!(placed.items.len(), 2);
    assert_eq!(placed.scope, "plugin");

    let shelves = service
        .list_featured_shelves(7, 0, "plugin")
        .await
        .expect("read the shelves");
    assert_eq!(shelves.len(), 1);
    assert_eq!(shelves[0].shelf_code, "editor-picks");
    assert_eq!(
        shelves[0]
            .items
            .iter()
            .map(|item| item.item_key.as_str())
            .collect::<Vec<_>>(),
        vec!["alpha", "beta"]
    );

    // Another scope never borrows it.
    let skills = service.list_featured_shelves(7, 0, "skill").await.expect("scope");
    assert!(skills.is_empty());
}

#[tokio::test]
async fn replacing_a_shelf_replaces_its_member_set() {
    let service = service();
    service
        .upsert_featured_shelf(7, 0, 1, &command("collection", &["alpha", "beta"]))
        .await
        .expect("place");

    let replaced = service
        .upsert_featured_shelf(7, 0, 1, &command("collection", &["beta", "gamma"]))
        .await
        .expect("replace");
    assert_eq!(
        replaced
            .items
            .iter()
            .map(|item| item.item_key.as_str())
            .collect::<Vec<_>>(),
        vec!["beta", "gamma"],
        "a member dropped from the request is dropped from the shelf"
    );

    let shelves = service.list_featured_shelves(7, 0, "plugin").await.expect("read");
    assert_eq!(shelves.len(), 1, "replacing does not duplicate the shelf");
    assert_eq!(shelves[0].id, replaced.id, "the shelf keeps its identity");
}

#[tokio::test]
async fn removing_a_shelf_removes_it_and_its_members() {
    let service = service();
    service
        .upsert_featured_shelf(7, 0, 1, &command("item", &["alpha"]))
        .await
        .expect("place");
    service
        .delete_featured_shelf(7, 0, "plugin", "editor-picks")
        .await
        .expect("remove");
    assert!(service
        .list_featured_shelves(7, 0, "plugin")
        .await
        .expect("read")
        .is_empty());

    // Removing a shelf that is not there is not an error.
    service
        .delete_featured_shelf(7, 0, "plugin", "editor-picks")
        .await
        .expect("a missing shelf is a no-op");
}

#[tokio::test]
async fn a_malformed_shelf_is_rejected_before_it_is_stored() {
    let service = service();

    // An item shelf holds exactly one member.
    let error = service
        .upsert_featured_shelf(7, 0, 1, &command("item", &["alpha", "beta"]))
        .await;
    assert!(error.is_err(), "kind and member count must agree");

    // Duplicate members are ambiguous.
    let error = service
        .upsert_featured_shelf(7, 0, 1, &command("collection", &["alpha", "alpha"]))
        .await;
    assert!(error.is_err(), "a member key is unique inside its shelf");

    // An unknown scope is a caller mistake.
    let mut wrong_scope = command("collection", &["alpha"]);
    wrong_scope.scope = "widget".to_string();
    assert!(service.upsert_featured_shelf(7, 0, 1, &wrong_scope).await.is_err());

    // A shelf without a title has nothing to show.
    let mut untitled = command("collection", &["alpha"]);
    untitled.title = "  ".to_string();
    assert!(service.upsert_featured_shelf(7, 0, 1, &untitled).await.is_err());

    // Nothing was stored by any of the rejected requests.
    assert!(service
        .list_featured_shelves(7, 0, "plugin")
        .await
        .expect("read")
        .is_empty());
}
