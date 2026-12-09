use app::jobs::CheckMonitor;
use app::models::{AlertContact, AlertKind, ApiKey, Check, Incident, Monitor, User};
use app::notifications::{AgentContext, MonitorDown, SIGNATURE_HEADER};
use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client;
use laravel::model::create;
use laravel::notification;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use sha2::Sha256;

async fn create_account() -> laravel::Result<User> {
    create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await
}

async fn webhook(secret: Option<&str>) -> laravel::Result<AlertContact> {
    create!(AlertContact {
        name: "Agent",
        kind: AlertKind::Webhook,
        target: "https://n8n.example.com/hook",
        enabled: true,
        secret: secret.map(str::to_string),
    })
    .await
}

async fn create_shop() -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "Shop",
        url: "https://shop.example.com",
        down_confirmations: 1,
        repository: "AnthonyMarcelin/shop",
        agent_notes: "Deployed on Forge. Logs in Sentry, project shop.",
    })
    .await
}

fn monitor_form(repository: &'static str) -> Vec<(&'static str, &'static str)> {
    vec![
        ("name", "Shop"),
        ("kind", "http"),
        ("url", "https://shop.example.com"),
        ("interval_seconds", "60"),
        ("timeout_seconds", "10"),
        ("status_code_min", "200"),
        ("status_code_max", "399"),
        ("down_confirmations", "3"),
        ("repository", repository),
        ("agent_notes", "Check the queue worker first."),
    ]
}

fn contact_form(kind: &'static str, target: &'static str) -> Vec<(&'static str, &'static str)> {
    vec![
        ("name", "Agent"),
        ("kind", kind),
        ("target", target),
        ("enabled", "true"),
    ]
}

fn hmac_hex(secret: &str, body: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("any key length");
    mac.update(body);

    hex::encode(mac.finalize().into_bytes())
}

async fn check(monitor: &Monitor) -> laravel::Result<Monitor> {
    Monitor::find_or_fail(monitor.id).await
}

#[laravel::test]
async fn the_agent_fields_are_saved_and_given_to_the_api(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.post("/monitors")
        .acting_as(&user)
        .form(monitor_form("AnthonyMarcelin/shop"))
        .await
        .assert_redirect_to("/monitors");

    let monitor = Monitor::all().await?.remove(0);
    assert_eq!(monitor.repository.as_deref(), Some("AnthonyMarcelin/shop"));
    assert_eq!(monitor.agent_notes.as_deref(), Some("Check the queue worker first."));

    create!(ApiKey {
        user_id: user.id,
        name: "Claude",
        token_hash: ApiKey::hash("mu_test"),
    })
    .await?;
    app.get(format!("/api/monitors/{}", monitor.id))
        .token("mu_test")
        .await
        .assert_ok()
        .assert_json_path("repository", "AnthonyMarcelin/shop")
        .assert_json_path("agent_notes", "Check the queue worker first.");

    Ok(())
}

#[laravel::test]
async fn the_repository_reads_like_owner_slash_name(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    for repository in [
        "shop",
        "https://github.com/AnthonyMarcelin/shop",
        "Anthony Marcelin/shop",
    ] {
        app.post("/monitors")
            .acting_as(&user)
            .from("/monitors/create")
            .form(monitor_form(repository))
            .await
            .assert_redirect_back_with_errors(&["repository"]);
    }

    app.post("/monitors")
        .acting_as(&user)
        .form(monitor_form("my-group/sub.group/shop_v2"))
        .await
        .assert_redirect_to("/monitors");

    Ok(())
}

#[laravel::test]
async fn only_webhook_contacts_get_a_signing_secret(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.post("/alert-contacts")
        .acting_as(&user)
        .form(contact_form("webhook", "https://n8n.example.com/hook"))
        .await
        .assert_redirect_to("/alert-contacts");
    app.post("/alert-contacts")
        .acting_as(&user)
        .form(contact_form("email", "anthony@example.com"))
        .await
        .assert_redirect_to("/alert-contacts");

    let contacts = AlertContact::query().order_by(AlertContact::id).get().await?;
    let secret = contacts[0].secret.clone().expect("the webhook has a secret");
    assert_eq!(secret.len(), 40);
    assert_eq!(contacts[1].secret, None);

    app.get(format!("/alert-contacts/{}/edit", contacts[0].id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("secret", secret.as_str())
        .missing("contact.secret");

    Ok(())
}

#[laravel::test]
async fn editing_a_webhook_keeps_its_secret(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let contact = webhook(Some("kept-secret")).await?;

    app.put(format!("/alert-contacts/{}", contact.id))
        .acting_as(&user)
        .form(contact_form("webhook", "https://n8n.example.com/other"))
        .await
        .assert_redirect_to("/alert-contacts");
    assert_eq!(
        AlertContact::find_or_fail(contact.id).await?.secret.as_deref(),
        Some("kept-secret")
    );

    app.put(format!("/alert-contacts/{}", contact.id))
        .acting_as(&user)
        .form(contact_form("email", "anthony@example.com"))
        .await
        .assert_redirect_to("/alert-contacts");
    assert_eq!(AlertContact::find_or_fail(contact.id).await?.secret, None);

    Ok(())
}

#[laravel::test]
async fn a_down_gives_the_agent_what_it_needs_to_investigate(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with("shop.example.com", 503)
        .with("n8n.example.com", 200);
    let monitor = create_shop().await?;
    monitor
        .alert_contacts()
        .attach([&webhook(Some("s3cret")).await?])
        .await?;
    for minutes in 1..=12 {
        create!(Check {
            monitor_id: monitor.id,
            checked_at: Timestamp::now() - (minutes * 60).seconds(),
            up: true,
            status_code: Some(200),
            latency_ms: Some(120),
        })
        .await?;
    }

    app.job(CheckMonitor {
        monitor: check(&monitor).await?,
    })
    .await
    .assert_succeeded();

    let incident = Incident::all().await?.remove(0);
    let sent = http.sent();
    let request = sent
        .iter()
        .find(|request| request.url().contains("n8n.example.com"))
        .expect("the webhook was called");
    let data = request.data();
    let agent = &data["agent"];

    assert_eq!(data["event"], "down");
    assert_eq!(agent["incident_id"], incident.id);
    assert_eq!(agent["monitor_id"], monitor.id);
    assert_eq!(agent["repository"], "AnthonyMarcelin/shop");
    assert_eq!(agent["agent_notes"], "Deployed on Forge. Logs in Sentry, project shop.");
    assert!(
        agent["api_url"]
            .as_str()
            .is_some_and(|url| url.ends_with(&format!("/api/monitors/{}", monitor.id)))
    );
    assert_eq!(agent["failed_check"]["status_code"], 503);
    assert_eq!(agent["failed_check"]["up"], false);
    assert_eq!(agent["failed_check"]["error"], "Status 503 is outside 200-299");
    assert_eq!(agent["recent_checks"].as_array().map(Vec::len), Some(10));
    assert_eq!(agent["recent_checks"][0]["up"], false);
    assert_eq!(agent["recent_checks"][1]["up"], true);

    assert_eq!(
        request.header(SIGNATURE_HEADER),
        Some(format!("sha256={}", hmac_hex("s3cret", request.body())).as_str())
    );

    Ok(())
}

#[laravel::test]
async fn the_recovery_points_to_the_same_incident(app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with("shop.example.com", client::sequence().push(503).push(200))
        .with("n8n.example.com", 200);
    let monitor = create_shop().await?;
    monitor
        .alert_contacts()
        .attach([&webhook(Some("s3cret")).await?])
        .await?;

    for _ in 0..2 {
        app.job(CheckMonitor {
            monitor: check(&monitor).await?,
        })
        .await
        .assert_succeeded();
    }

    let incident = Incident::all().await?.remove(0);
    let payloads: Vec<_> = http
        .sent()
        .iter()
        .filter(|request| request.url().contains("n8n.example.com"))
        .map(|request| request.data())
        .collect();

    assert_eq!(payloads.len(), 2);
    assert_eq!(payloads[1]["event"], "up");
    assert_eq!(payloads[1]["agent"]["incident_id"], incident.id);
    assert_eq!(payloads[0]["agent"]["incident_id"], incident.id);
    assert!(payloads[1]["agent"]["failed_check"].is_null());

    Ok(())
}

#[laravel::test]
async fn a_webhook_without_a_secret_is_sent_unsigned(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with("n8n.example.com", 200);
    let contact = webhook(None).await?;

    notification::to(&contact)
        .send(MonitorDown {
            monitor_name: "Shop".to_string(),
            monitor_url: "https://shop.example.com".to_string(),
            link: "http://localhost:8000/monitors/1".to_string(),
            cause: None,
            started_at: Timestamp::now(),
            agent: AgentContext {
                incident_id: Some(1),
                monitor_id: 1,
                repository: None,
                agent_notes: None,
                api_url: "http://localhost:8000/api/monitors/1".to_string(),
                failed_check: None,
                recent_checks: Vec::new(),
            },
        })
        .await?;

    http.assert_sent(|request| {
        request.url() == "https://n8n.example.com/hook"
            && request.header(SIGNATURE_HEADER).is_none()
            && request.data()["agent"]["repository"].is_null()
    });

    Ok(())
}
