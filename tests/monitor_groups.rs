use app::models::{Monitor, MonitorGroup, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn create_account() -> laravel::Result<User> {
    create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await
}

async fn create_group(name: &str) -> laravel::Result<MonitorGroup> {
    create!(MonitorGroup { name: name }).await
}

async fn create_monitor(name: &str, group_id: Option<u64>) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: name,
        url: "https://example.com",
        group_id: group_id,
    })
    .await
}

fn monitor_form(group_id: &str) -> Vec<(&'static str, String)> {
    [
        ("name", "Shop"),
        ("kind", "http"),
        ("url", "https://shop.example.com"),
        ("interval_seconds", "300"),
        ("timeout_seconds", "10"),
        ("status_code_min", "200"),
        ("status_code_max", "399"),
        ("down_confirmations", "2"),
    ]
    .into_iter()
    .map(|(name, value)| (name, value.to_string()))
    .chain([("group_id", group_id.to_string())])
    .collect()
}

#[laravel::test]
async fn guests_cannot_manage_groups(app: Application) -> laravel::Result<()> {
    app.get("/monitor-groups").await.assert_redirect_to("/login");
    app.post("/monitor-groups")
        .form([("name", "Client Dupont")])
        .await
        .assert_redirect_to("/login");

    assert!(MonitorGroup::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn the_index_lists_groups_with_their_monitor_count(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let dupont = create_group("Client Dupont").await?;
    create_group("Homelab").await?;
    create_monitor("Shop", Some(dupont.id)).await?;
    create_monitor("Blog", Some(dupont.id)).await?;
    create_monitor("Router", None).await?;

    app.get("/monitor-groups")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("monitor-groups/Index")
        .has_count("groups", 2)
        .equals("groups.0.name", "Client Dupont")
        .equals("groups.0.monitors_count", 2)
        .equals("groups.1.name", "Homelab")
        .equals("groups.1.monitors_count", 0);

    Ok(())
}

#[laravel::test]
async fn a_group_is_created_and_renamed(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.post("/monitor-groups")
        .acting_as(&user)
        .form([("name", "Client Dupont")])
        .await
        .assert_redirect_to("/monitor-groups");

    let group = MonitorGroup::all().await?.remove(0);
    assert_eq!(group.name, "Client Dupont");

    app.put(format!("/monitor-groups/{}", group.id))
        .acting_as(&user)
        .form([("name", "Dupont & Fils")])
        .await
        .assert_redirect_to("/monitor-groups");

    assert_eq!(MonitorGroup::find_or_fail(group.id).await?.name, "Dupont & Fils");

    Ok(())
}

#[laravel::test]
async fn group_names_are_required_and_unique(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let dupont = create_group("Client Dupont").await?;
    let homelab = create_group("Homelab").await?;

    for name in ["", "Client Dupont"] {
        app.post("/monitor-groups")
            .acting_as(&user)
            .from("/monitor-groups")
            .form([("name", name)])
            .await
            .assert_redirect_back_with_errors(&["name"]);
    }

    app.put(format!("/monitor-groups/{}", homelab.id))
        .acting_as(&user)
        .from("/monitor-groups")
        .form([("name", "Client Dupont")])
        .await
        .assert_redirect_back_with_errors(&["name"]);

    app.put(format!("/monitor-groups/{}", dupont.id))
        .acting_as(&user)
        .form([("name", "Client Dupont")])
        .await
        .assert_redirect_to("/monitor-groups");

    assert_eq!(MonitorGroup::all().await?.len(), 2);

    Ok(())
}

#[laravel::test]
async fn deleting_a_group_keeps_its_monitors(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let dupont = create_group("Client Dupont").await?;
    let shop = create_monitor("Shop", Some(dupont.id)).await?;

    app.delete(format!("/monitor-groups/{}", dupont.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/monitor-groups");

    assert!(MonitorGroup::all().await?.is_empty());
    assert_eq!(Monitor::find_or_fail(shop.id).await?.group_id, None);

    Ok(())
}

#[laravel::test]
async fn a_monitor_is_put_in_a_group_from_the_form(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let dupont = create_group("Client Dupont").await?;

    app.post("/monitors")
        .acting_as(&user)
        .form(monitor_form(&dupont.id.to_string()))
        .await
        .assert_redirect_to("/monitors");

    let shop = Monitor::all().await?.remove(0);
    assert_eq!(shop.group_id, Some(dupont.id));

    app.put(format!("/monitors/{}", shop.id))
        .acting_as(&user)
        .form(monitor_form(""))
        .await
        .assert_redirect_to("/monitors");

    assert_eq!(Monitor::find_or_fail(shop.id).await?.group_id, None);

    Ok(())
}

#[laravel::test]
async fn an_unknown_group_is_rejected(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.post("/monitors")
        .acting_as(&user)
        .from("/monitors/create")
        .form(monitor_form("999"))
        .await
        .assert_redirect_back_with_errors(&["group_id"]);

    assert!(Monitor::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn monitor_pages_get_the_groups(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let dupont = create_group("Client Dupont").await?;
    let shop = create_monitor("Shop", Some(dupont.id)).await?;

    app.get("/monitors")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("groups", 1)
        .equals("monitors.0.group_id", dupont.id);

    app.get("/monitors/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("groups.0.name", "Client Dupont");

    app.get(format!("/monitors/{}/edit", shop.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("groups.0.name", "Client Dupont")
        .equals("monitor.group_id", dupont.id);

    Ok(())
}
