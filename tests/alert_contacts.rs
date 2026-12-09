use app::models::{AlertContact, AlertKind, User};
use app::notifications::{Ntfy, TestAlert};
use laravel::http::client;
use laravel::model::create;
use laravel::notification;
use laravel::testing::prelude::*;

async fn create_account() -> laravel::Result<User> {
    create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await
}

async fn create_contact(kind: AlertKind, target: &str, enabled: bool) -> laravel::Result<AlertContact> {
    create!(AlertContact {
        name: "Phone",
        kind: kind,
        target: target,
        enabled: enabled,
    })
    .await
}

fn email_form() -> Vec<(&'static str, &'static str)> {
    vec![
        ("name", "Anthony"),
        ("kind", "email"),
        ("target", "anthony@example.com"),
        ("enabled", "true"),
    ]
}

fn ntfy_form(target: &'static str) -> Vec<(&'static str, &'static str)> {
    vec![
        ("name", "Phone"),
        ("kind", "ntfy"),
        ("target", target),
        ("enabled", "true"),
    ]
}

#[laravel::test]
async fn guests_cannot_reach_the_alert_contacts(app: Application) -> laravel::Result<()> {
    let contact = create_contact(AlertKind::Email, "anthony@example.com", true).await?;
    let url = format!("/alert-contacts/{}", contact.id);

    app.get("/alert-contacts").await.assert_redirect_to("/login");
    app.get("/alert-contacts/create").await.assert_redirect_to("/login");
    app.post("/alert-contacts")
        .form(email_form())
        .await
        .assert_redirect_to("/login");
    app.put(&url).form(email_form()).await.assert_redirect_to("/login");
    app.delete(&url).await.assert_redirect_to("/login");
    app.post(format!("{url}/test")).await.assert_redirect_to("/login");

    assert_eq!(AlertContact::all().await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn the_contacts_are_listed_by_name(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    create!(AlertContact {
        name: "Phone",
        kind: AlertKind::Ntfy,
        target: "https://ntfy.sh/alerts",
    })
    .await?;
    create!(AlertContact {
        name: "Anthony",
        kind: AlertKind::Email,
        target: "anthony@example.com",
    })
    .await?;

    app.get("/alert-contacts")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("alert-contacts/Index")
        .has_count("contacts", 2)
        .equals("contacts.0.name", "Anthony")
        .equals("contacts.1.kind", "ntfy");

    Ok(())
}

#[laravel::test]
async fn an_email_contact_is_created(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.post("/alert-contacts")
        .acting_as(&user)
        .form(email_form())
        .await
        .assert_redirect_to("/alert-contacts");

    let contacts = AlertContact::all().await?;
    assert_eq!(contacts.len(), 1);
    assert_eq!(contacts[0].kind, AlertKind::Email);
    assert_eq!(contacts[0].target, "anthony@example.com");
    assert!(contacts[0].enabled);

    Ok(())
}

#[laravel::test]
async fn an_ntfy_contact_is_created_disabled(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let form: Vec<_> = ntfy_form("https://ntfy.example.com/alerts")
        .into_iter()
        .filter(|(name, _)| *name != "enabled")
        .collect();

    app.post("/alert-contacts")
        .acting_as(&user)
        .form(form)
        .await
        .assert_redirect_to("/alert-contacts");

    let contact = &AlertContact::all().await?[0];
    assert_eq!(contact.kind, AlertKind::Ntfy);
    assert!(!contact.enabled);

    Ok(())
}

#[laravel::test]
async fn the_destination_must_match_the_type(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let cases = [
        vec![("name", "Anthony"), ("kind", "email"), ("target", "not an email")],
        vec![
            ("name", "Anthony"),
            ("kind", "email"),
            ("target", "https://ntfy.sh/alerts"),
        ],
        vec![("name", "Phone"), ("kind", "ntfy"), ("target", "anthony@example.com")],
        vec![("name", "Phone"), ("kind", "ntfy"), ("target", "ftp://ntfy.sh/alerts")],
        vec![("name", "Phone"), ("kind", "ntfy"), ("target", "https://ntfy.sh/")],
    ];

    for form in cases {
        app.post("/alert-contacts")
            .acting_as(&user)
            .from("/alert-contacts/create")
            .form(form)
            .await
            .assert_redirect_back_with_errors(&["target"]);
    }

    assert!(AlertContact::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn missing_fields_and_unknown_types_are_rejected(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.post("/alert-contacts")
        .acting_as(&user)
        .from("/alert-contacts/create")
        .form([("name", ""), ("kind", "sms"), ("target", "")])
        .await
        .assert_redirect_back_with_errors(&["name", "kind", "target"]);

    Ok(())
}

#[laravel::test]
async fn a_contact_is_updated(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let contact = create_contact(AlertKind::Email, "old@example.com", true).await?;

    app.put(format!("/alert-contacts/{}", contact.id))
        .acting_as(&user)
        .form(ntfy_form("https://ntfy.sh/new-topic"))
        .await
        .assert_redirect_to("/alert-contacts");

    let contact = AlertContact::find_or_fail(contact.id).await?;
    assert_eq!(contact.kind, AlertKind::Ntfy);
    assert_eq!(contact.target, "https://ntfy.sh/new-topic");

    Ok(())
}

#[laravel::test]
async fn the_edit_form_holds_the_contact(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let contact = create_contact(AlertKind::Ntfy, "https://ntfy.sh/alerts", false).await?;

    app.get(format!("/alert-contacts/{}/edit", contact.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("alert-contacts/Edit")
        .equals("contact.target", "https://ntfy.sh/alerts")
        .equals("contact.enabled", false);

    Ok(())
}

#[laravel::test]
async fn a_contact_is_deleted(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let contact = create_contact(AlertKind::Email, "anthony@example.com", true).await?;

    app.delete(format!("/alert-contacts/{}", contact.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/alert-contacts");

    assert!(AlertContact::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_test_alert_reaches_only_that_contact_even_when_disabled(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let user = create_account().await?;
    let muted = create_contact(AlertKind::Ntfy, "https://ntfy.sh/alerts", false).await?;
    let other = create_contact(AlertKind::Email, "other@example.com", true).await?;

    app.post(format!("/alert-contacts/{}/test", muted.id))
        .acting_as(&user)
        .from("/alert-contacts")
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast.kind", "success")
        .flash("toast.message", "Test alert sent to Phone.");

    notifications.assert_sent_to_where::<TestAlert>(&muted, |sent| {
        !sent.queued()
            && sent
                .message::<Ntfy>()
                .is_some_and(|message| message.title == "Test alert from monitor-uptime")
    });
    notifications.assert_not_sent_to::<TestAlert>(&other);

    Ok(())
}

#[laravel::test]
async fn a_failed_test_alert_shows_the_error(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("ntfy.example.com", 500);
    let user = create_account().await?;
    let contact = create_contact(AlertKind::Ntfy, "https://ntfy.example.com/alerts", true).await?;

    app.post(format!("/alert-contacts/{}/test", contact.id))
        .acting_as(&user)
        .from("/alert-contacts")
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast.kind", "error");

    Ok(())
}
