use app::models::{AlertContact, AlertKind, Monitor, User};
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

async fn contact(name: &str) -> laravel::Result<AlertContact> {
    create!(AlertContact {
        name: name,
        kind: AlertKind::Email,
        target: "anthony@example.com",
    })
    .await
}

async fn create_monitor(name: &str) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: name,
        url: "https://example.com",
    })
    .await
}

fn monitor_form(contact_ids: &[u64]) -> Vec<(String, String)> {
    let mut form: Vec<(String, String)> = [
        ("name", "Example"),
        ("kind", "http"),
        ("url", "https://example.com"),
        ("interval_seconds", "60"),
        ("timeout_seconds", "10"),
        ("status_code_min", "200"),
        ("status_code_max", "299"),
        ("down_confirmations", "2"),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_string(), value.to_string()))
    .collect();

    for (index, id) in contact_ids.iter().enumerate() {
        form.push((format!("alert_contact_ids[{index}]"), id.to_string()));
    }

    form
}

async fn linked_ids(monitor_id: u64) -> laravel::Result<Vec<u64>> {
    let monitor = Monitor::find_or_fail(monitor_id).await?;
    let mut ids: Vec<u64> = monitor
        .alert_contacts()
        .get()
        .await?
        .into_iter()
        .map(|contact| contact.id)
        .collect();
    ids.sort();

    Ok(ids)
}

#[laravel::test]
async fn the_create_form_lists_every_contact(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    contact("Phone").await?;
    contact("Anthony").await?;

    app.get("/monitors/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("monitors/Create")
        .has_count("contacts", 2)
        .equals("contacts.0.name", "Anthony");

    Ok(())
}

#[laravel::test]
async fn a_new_monitor_alerts_the_chosen_contacts(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let chosen = contact("Anthony").await?;
    contact("Phone").await?;

    app.post("/monitors")
        .acting_as(&user)
        .form(monitor_form(&[chosen.id]))
        .await
        .assert_redirect_to("/monitors");

    let monitor = &Monitor::all().await?[0];
    assert_eq!(linked_ids(monitor.id).await?, vec![chosen.id]);

    Ok(())
}

#[laravel::test]
async fn a_monitor_can_have_no_contacts(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    contact("Anthony").await?;

    app.post("/monitors")
        .acting_as(&user)
        .form(monitor_form(&[]))
        .await
        .assert_redirect_to("/monitors");

    let monitor = &Monitor::all().await?[0];
    assert!(linked_ids(monitor.id).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn editing_a_monitor_replaces_its_contacts(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let old = contact("Old").await?;
    let kept = contact("Kept").await?;
    let added = contact("Added").await?;
    let monitor = create_monitor("Example").await?;
    monitor.alert_contacts().attach([&old, &kept]).await?;

    app.get(format!("/monitors/{}/edit", monitor.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("monitors/Edit")
        .has_count("contacts", 3)
        .has_count("alert_contact_ids", 2);

    app.put(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .form(monitor_form(&[kept.id, added.id]))
        .await
        .assert_redirect_to("/monitors");

    let mut expected = vec![kept.id, added.id];
    expected.sort();
    assert_eq!(linked_ids(monitor.id).await?, expected);

    Ok(())
}

#[laravel::test]
async fn unknown_contacts_are_rejected(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.post("/monitors")
        .acting_as(&user)
        .from("/monitors/create")
        .form(monitor_form(&[999]))
        .await
        .assert_redirect_back_with_errors(&["alert_contact_ids.0"]);

    assert!(Monitor::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_new_contact_can_follow_every_monitor(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let shop = create_monitor("Shop").await?;
    let blog = create_monitor("Blog").await?;

    app.post("/alert-contacts")
        .acting_as(&user)
        .form([
            ("name", "Anthony"),
            ("kind", "email"),
            ("target", "anthony@example.com"),
            ("enabled", "true"),
            ("alert_all_monitors", "true"),
        ])
        .await
        .assert_redirect_to("/alert-contacts");

    let contact = &AlertContact::all().await?[0];
    assert_eq!(linked_ids(shop.id).await?, vec![contact.id]);
    assert_eq!(linked_ids(blog.id).await?, vec![contact.id]);

    Ok(())
}

#[laravel::test]
async fn a_new_contact_can_follow_no_monitor(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let shop = create_monitor("Shop").await?;

    app.post("/alert-contacts")
        .acting_as(&user)
        .form([
            ("name", "Anthony"),
            ("kind", "email"),
            ("target", "anthony@example.com"),
        ])
        .await
        .assert_redirect_to("/alert-contacts");

    assert!(linked_ids(shop.id).await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn deleting_a_contact_removes_its_links(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let gone = contact("Gone").await?;
    let kept = contact("Kept").await?;
    let monitor = create_monitor("Example").await?;
    monitor.alert_contacts().attach([&gone, &kept]).await?;

    app.delete(format!("/alert-contacts/{}", gone.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/alert-contacts");

    assert_eq!(linked_ids(monitor.id).await?, vec![kept.id]);

    Ok(())
}
