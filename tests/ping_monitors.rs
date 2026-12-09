use app::jobs::CheckMonitor;
use app::models::{Check, Incident, Monitor, MonitorKind, MonitorStatus, User};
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

async fn create_ping_monitor(host: &str) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "Router",
        kind: MonitorKind::Ping,
        host: Some(host),
        timeout_seconds: 1,
        down_confirmations: 1,
    })
    .await
}

async fn run_check(app: &Application, id: u64) -> laravel::Result<Monitor> {
    let monitor = Monitor::find_or_fail(id).await?;
    app.job(CheckMonitor { monitor }).await.assert_succeeded();
    Monitor::find_or_fail(id).await
}

fn ping_form(host: &'static str) -> Vec<(&'static str, &'static str)> {
    vec![
        ("name", "Router"),
        ("kind", "ping"),
        ("host", host),
        ("interval_seconds", "60"),
        ("timeout_seconds", "10"),
        ("status_code_min", "200"),
        ("status_code_max", "399"),
        ("down_confirmations", "2"),
    ]
}

#[laravel::test]
async fn a_host_that_answers_is_up_with_its_round_trip(app: Application) -> laravel::Result<()> {
    let monitor = create_ping_monitor("127.0.0.1").await?;

    let monitor = run_check(&app, monitor.id).await?;

    let check = Check::all().await?.remove(0);
    assert!(check.up, "{:?}", check.error);
    assert!(check.latency_ms.is_some());
    assert_eq!(check.status_code, None);
    assert_eq!(monitor.status, Some(MonitorStatus::Up));

    Ok(())
}

#[laravel::test]
async fn a_silent_host_goes_down_after_the_timeout(app: Application) -> laravel::Result<()> {
    let monitor = create_ping_monitor("192.0.2.1").await?;

    let monitor = run_check(&app, monitor.id).await?;

    assert_eq!(monitor.status, Some(MonitorStatus::Down));
    let cause = Incident::all().await?.remove(0).cause.unwrap_or_default();
    assert_eq!(cause, "No reply from 192.0.2.1 within 1 s");

    Ok(())
}

#[laravel::test]
async fn an_unknown_host_goes_down_with_a_readable_reason(app: Application) -> laravel::Result<()> {
    let monitor = create_ping_monitor("nothing-here.invalid").await?;

    run_check(&app, monitor.id).await?;

    let check = Check::all().await?.remove(0);
    assert!(!check.up);
    assert!(
        check
            .error
            .as_deref()
            .is_some_and(|error| error.starts_with("Could not resolve nothing-here.invalid")),
        "{:?}",
        check.error
    );

    Ok(())
}

#[laravel::test]
async fn a_ping_monitor_is_created_from_the_form(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let mut form = ping_form(" NAS.Example.com ");
    form.push(("port", "5432"));
    form.push(("url", "https://ignored.example.com"));

    app.post("/monitors").acting_as(&user).form(form).await;

    let monitor = Monitor::all().await?.remove(0);
    assert_eq!(monitor.kind, MonitorKind::Ping);
    assert_eq!(monitor.host.as_deref(), Some("nas.example.com"));
    assert_eq!(monitor.port, None);
    assert_eq!(monitor.url, None);
    assert_eq!(monitor.target(), "nas.example.com");

    Ok(())
}

#[laravel::test]
async fn the_host_is_required_and_validated(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    for host in ["", "https://nas.example.com", "nas example"] {
        app.post("/monitors")
            .acting_as(&user)
            .from("/monitors")
            .form(ping_form(host))
            .await
            .assert_redirect_back_with_errors(&["host"]);
    }

    assert!(Monitor::all().await?.is_empty());

    Ok(())
}
