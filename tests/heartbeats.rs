use app::console::dispatch_due_expiry_checks;
use app::jobs::{CheckCertificate, CheckDomain, CheckMonitor};
use app::models::{AlertContact, AlertKind, Check, Incident, Monitor, MonitorKind, MonitorStatus, User};
use app::notifications::{MonitorDown, MonitorUp};
use laravel::http::Method;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::{notification, queue};

async fn create_account() -> laravel::Result<User> {
    create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await
}

async fn create_heartbeat(next_check_at: Timestamp) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "Backups",
        kind: MonitorKind::Heartbeat,
        heartbeat_token: Some("backup-token"),
        interval_seconds: 3600,
        grace_seconds: 600,
        next_check_at: Some(next_check_at),
    })
    .await
}

fn heartbeat_form() -> Vec<(&'static str, &'static str)> {
    vec![
        ("name", "Backups"),
        ("kind", "heartbeat"),
        ("interval_seconds", "3600"),
        ("grace_seconds", "600"),
        ("timeout_seconds", "10"),
        ("status_code_min", "200"),
        ("status_code_max", "399"),
        ("down_confirmations", "3"),
    ]
}

async fn run_check(app: &Application, id: u64) -> laravel::Result<Monitor> {
    let monitor = Monitor::find_or_fail(id).await?;
    app.job(CheckMonitor { monitor }).await.assert_succeeded();
    Monitor::find_or_fail(id).await
}

#[laravel::test]
async fn a_heartbeat_is_created_without_url_and_with_a_token(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let before = Timestamp::now();

    let mut form = heartbeat_form();
    form.push(("url", "https://ignored.example.com"));
    app.post("/monitors").acting_as(&user).form(form).await;

    let monitor = Monitor::all().await?.remove(0);
    assert_eq!(monitor.kind, MonitorKind::Heartbeat);
    assert_eq!(monitor.url, None);
    assert_eq!(monitor.grace_seconds, 600);
    assert_eq!(monitor.heartbeat_token.as_ref().map(String::len), Some(32));
    assert!(
        monitor
            .next_check_at
            .is_some_and(|deadline| deadline >= before + 4200.seconds())
    );

    Ok(())
}

#[laravel::test]
async fn an_http_monitor_still_needs_a_url(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let form: Vec<_> = heartbeat_form()
        .into_iter()
        .map(|(name, value)| (name, if name == "kind" { "http" } else { value }))
        .collect();

    app.post("/monitors")
        .acting_as(&user)
        .from("/monitors")
        .form(form)
        .await
        .assert_redirect_back_with_errors(&["url"]);

    assert!(Monitor::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_ping_records_an_up_check_and_pushes_the_deadline(app: Application) -> laravel::Result<()> {
    let monitor = create_heartbeat(Timestamp::now() + 10.minutes()).await?;
    let before = Timestamp::now();

    app.get("/heartbeat/backup-token").await.assert_ok().assert_see("OK");

    let monitor = Monitor::find_or_fail(monitor.id).await?;
    assert_eq!(monitor.status, Some(MonitorStatus::Up));
    assert!(
        monitor
            .next_check_at
            .is_some_and(|deadline| deadline >= before + 4200.seconds())
    );

    let checks = Check::all().await?;
    assert_eq!(checks.len(), 1);
    assert!(checks[0].up);

    Ok(())
}

#[laravel::test]
async fn post_and_head_pings_work_too(app: Application) -> laravel::Result<()> {
    create_heartbeat(Timestamp::now() + 10.minutes()).await?;

    app.post("/heartbeat/backup-token").await.assert_ok();
    app.request(Method::HEAD, "/heartbeat/backup-token").await.assert_ok();

    assert_eq!(Check::all().await?.len(), 2);

    Ok(())
}

#[laravel::test]
async fn unknown_tokens_and_http_monitors_are_not_found(app: Application) -> laravel::Result<()> {
    create!(Monitor {
        name: "Shop",
        url: "https://example.com",
        heartbeat_token: Some("old-token"),
    })
    .await?;

    app.get("/heartbeat/nobody").await.assert_not_found();
    app.get("/heartbeat/old-token").await.assert_not_found();

    assert!(Check::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_paused_heartbeat_ignores_pings(app: Application) -> laravel::Result<()> {
    let monitor = create_heartbeat(Timestamp::now() + 10.minutes()).await?;
    laravel::model::update!(Monitor::query().filter(Monitor::id.eq(monitor.id)) { paused: true }).await?;

    app.get("/heartbeat/backup-token").await.assert_ok();

    assert!(Check::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_missed_deadline_goes_down_at_once_and_alerts(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let contact = create!(AlertContact {
        name: "Anthony",
        kind: AlertKind::Email,
        target: "anthony@example.com",
        enabled: true,
    })
    .await?;
    let monitor = create_heartbeat(Timestamp::now() - 1.minutes()).await?;
    monitor.alert_contacts().attach(&contact).await?;

    let monitor = run_check(&app, monitor.id).await?;

    assert_eq!(monitor.status, Some(MonitorStatus::Down));
    let incidents = Incident::all().await?;
    assert_eq!(incidents.len(), 1);
    assert_eq!(
        incidents[0].cause.as_deref(),
        Some("No heartbeat received within 70 min")
    );
    notifications.assert_sent_to_where::<MonitorDown>(&contact, |sent| {
        sent.mail().is_some_and(|mail| mail.subject() == "Backups is down")
    });

    Ok(())
}

#[laravel::test]
async fn the_next_ping_resolves_the_incident(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let contact = create!(AlertContact {
        name: "Anthony",
        kind: AlertKind::Email,
        target: "anthony@example.com",
        enabled: true,
    })
    .await?;
    let monitor = create_heartbeat(Timestamp::now() - 1.minutes()).await?;
    monitor.alert_contacts().attach(&contact).await?;
    run_check(&app, monitor.id).await?;

    app.get("/heartbeat/backup-token").await.assert_ok();

    let monitor = Monitor::find_or_fail(monitor.id).await?;
    assert_eq!(monitor.status, Some(MonitorStatus::Up));
    assert!(Incident::all().await?[0].resolved_at.is_some());
    notifications.assert_sent_times::<MonitorUp>(1);

    Ok(())
}

#[laravel::test]
async fn heartbeats_skip_the_expiry_checks(_app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    create_heartbeat(Timestamp::now() + 10.minutes()).await?;

    dispatch_due_expiry_checks().await?;

    queue.assert_not_pushed::<CheckCertificate>();
    queue.assert_not_pushed::<CheckDomain>();

    Ok(())
}

#[laravel::test]
async fn the_detail_page_shows_the_ping_url_of_a_heartbeat(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let heartbeat = create_heartbeat(Timestamp::now() + 10.minutes()).await?;
    let shop = create!(Monitor {
        name: "Shop",
        url: "https://example.com",
    })
    .await?;

    app.get(format!("/monitors/{}", heartbeat.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .satisfies("heartbeat_url", |url: String| url.ends_with("/heartbeat/backup-token"))
        .equals("monitor.kind", "heartbeat")
        .equals("monitor.grace_seconds", 600);

    app.get(format!("/monitors/{}", shop.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("heartbeat_url", serde_json::Value::Null)
        .equals("monitor.kind", "http");

    Ok(())
}
