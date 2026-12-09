use app::models::{ApiKey, Check, Incident, Monitor, MonitorGroup, MonitorStatus, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

const TOKEN: &str = "mu_test_token_for_the_agent_api_0123456789";

async fn create_account() -> laravel::Result<User> {
    create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await
}

async fn create_key(user: &User, token: &str) -> laravel::Result<ApiKey> {
    create!(ApiKey {
        user_id: user.id,
        name: "Claude",
        token_hash: ApiKey::hash(token),
    })
    .await
}

async fn create_shop() -> laravel::Result<Monitor> {
    let group = create!(MonitorGroup { name: "Client Dupont" }).await?;

    create!(Monitor {
        name: "Shop",
        url: "https://shop.example.com",
        group_id: Some(group.id),
        heartbeat_token: Some("secret-heartbeat-token"),
        status: Some(MonitorStatus::Down),
        first_checked_at: Some(Timestamp::now() - 48.hours()),
    })
    .await
}

#[laravel::test]
async fn guests_cannot_manage_api_keys(app: Application) -> laravel::Result<()> {
    app.get("/api-keys").await.assert_redirect_to("/login");
    app.post("/api-keys")
        .form([("name", "Claude")])
        .await
        .assert_redirect_to("/login");

    assert!(ApiKey::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_new_key_is_shown_once_and_only_its_hash_is_stored(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    let response = app
        .post("/api-keys")
        .acting_as(&user)
        .form([("name", " Claude ")])
        .follow_redirects()
        .await;
    let page = response.assert_inertia();
    page.flash("new_key.name", "Claude")
        .equals("keys.0.name", "Claude")
        .missing("keys.0.token_hash");
    let token = page.page().flash["new_key"]["token"]
        .as_str()
        .expect("the token is flashed")
        .to_string();

    assert!(token.starts_with("mu_"));
    assert_eq!(token.len(), 43);
    let key = ApiKey::all().await?.remove(0);
    assert_eq!(key.name, "Claude");
    assert_eq!(key.user_id, user.id);
    assert_eq!(key.token_hash, ApiKey::hash(&token));
    assert_ne!(key.token_hash, token);

    app.get("/api/monitors").token(&token).await.assert_ok();

    app.get("/api-keys")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("api-keys/Index")
        .missing_flash("new_key");

    Ok(())
}

#[laravel::test]
async fn a_key_needs_a_name(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.post("/api-keys")
        .acting_as(&user)
        .from("/api-keys")
        .form([("name", "")])
        .await
        .assert_redirect_back_with_errors(&["name"]);

    assert!(ApiKey::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn the_api_refuses_missing_wrong_and_revoked_keys(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let key = create_key(&user, TOKEN).await?;

    app.get("/api/monitors")
        .header("accept", "application/json")
        .await
        .assert_unauthorized();
    app.get("/api/monitors").token("mu_wrong").await.assert_unauthorized();
    app.get("/api/monitors").token(TOKEN).await.assert_ok();

    app.delete(format!("/api-keys/{}", key.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/api-keys");
    app.get("/api/monitors").token(TOKEN).await.assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn using_a_key_records_when_it_was_last_used(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let key = create_key(&user, TOKEN).await?;
    assert_eq!(key.last_used_at, None);
    let before = Timestamp::now();

    app.get("/api/incidents").token(TOKEN).await.assert_ok();

    let used_at = ApiKey::find_or_fail(key.id).await?.last_used_at.expect("a last use");
    assert!(used_at >= before);

    Ok(())
}

#[laravel::test]
async fn the_monitor_list_describes_each_monitor_without_secrets(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    create_key(&user, TOKEN).await?;
    let shop = create_shop().await?;
    create!(Check {
        monitor_id: shop.id,
        checked_at: Timestamp::now() - 1.minutes(),
        up: false,
        status_code: Some(502),
    })
    .await?;

    app.get("/api/monitors")
        .token(TOKEN)
        .await
        .assert_ok()
        .assert_json_count(1)
        .assert_json_path("0.id", shop.id)
        .assert_json_path("0.name", "Shop")
        .assert_json_path("0.kind", "http")
        .assert_json_path("0.target", "https://shop.example.com")
        .assert_json_path("0.group", "Client Dupont")
        .assert_json_path("0.status", "down")
        .assert_json_path("0.paused", false)
        .assert_json_path("0.uptime.24h", 100.0)
        .assert_json_path_where("0.last_checked_at", |at: String| !at.is_empty())
        .assert_json_path_where("0.link", |link: String| {
            link.ends_with(&format!("/monitors/{}", shop.id))
        })
        .assert_json_missing_path("0.heartbeat_token")
        .assert_json_missing_path("0.failure_streak");

    Ok(())
}

#[laravel::test]
async fn a_monitor_comes_with_its_incidents_and_recent_checks(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    create_key(&user, TOKEN).await?;
    let shop = create_shop().await?;
    let now = Timestamp::now();
    for minutes in 1..=25 {
        create!(Check {
            monitor_id: shop.id,
            checked_at: now - minutes.minutes(),
            up: minutes > 3,
            status_code: Some(if minutes > 3 { 200 } else { 502 }),
            latency_ms: Some(120),
            error: (minutes <= 3).then_some("Status 502 is outside 200-299"),
        })
        .await?;
    }
    create!(Incident {
        monitor_id: shop.id,
        started_at: now - 30.hours(),
        resolved_at: Some(now - 29.hours()),
        cause: Some("Timed out after 10 s"),
    })
    .await?;
    let open = create!(Incident {
        monitor_id: shop.id,
        started_at: now - 3.minutes(),
        cause: Some("Status 502 is outside 200-299"),
    })
    .await?;

    app.get(format!("/api/monitors/{}", shop.id))
        .token(TOKEN)
        .await
        .assert_ok()
        .assert_json_path("name", "Shop")
        .assert_json_path("open_incident.id", open.id)
        .assert_json_path("open_incident.cause", "Status 502 is outside 200-299")
        .assert_json_path_where("open_incident.duration_seconds", |seconds: i64| {
            (180..200).contains(&seconds)
        })
        .assert_json_count_at("incidents", 2)
        .assert_json_path("incidents.0.id", open.id)
        .assert_json_path("incidents.1.duration_seconds", 3600)
        .assert_json_count_at("checks", 20)
        .assert_json_path("checks.0.up", false)
        .assert_json_path("checks.0.status_code", 502)
        .assert_json_path("checks.0.error", "Status 502 is outside 200-299")
        .assert_json_path("checks.19.up", true);

    app.get("/api/monitors/999").token(TOKEN).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn open_incidents_can_be_listed_alone(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    create_key(&user, TOKEN).await?;
    let shop = create_shop().await?;
    let now = Timestamp::now();
    create!(Incident {
        monitor_id: shop.id,
        started_at: now - 5.hours(),
        resolved_at: Some(now - 4.hours()),
    })
    .await?;
    let open = create!(Incident {
        monitor_id: shop.id,
        started_at: now - 10.minutes(),
    })
    .await?;

    app.get("/api/incidents").token(TOKEN).await.assert_json_count(2);
    app.get("/api/incidents?open=true")
        .token(TOKEN)
        .await
        .assert_json_count(1)
        .assert_json_path("0.id", open.id)
        .assert_json_path("0.monitor_id", shop.id)
        .assert_json_path("0.resolved_at", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn a_key_can_be_allowed_to_make_changes(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.post("/api-keys")
        .acting_as(&user)
        .json(serde_json::json!({ "name": "Claude", "can_write": true }))
        .await;
    app.post("/api-keys")
        .acting_as(&user)
        .json(serde_json::json!({ "name": "Reader" }))
        .await;

    let keys = ApiKey::query().order_by(ApiKey::name).get().await?;
    assert_eq!(keys.len(), 2);
    assert!(keys[0].can_write);
    assert!(!keys[1].can_write);

    Ok(())
}
