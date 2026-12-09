use app::jobs::CheckMonitor;
use app::models::{Check, Incident, Monitor, MonitorKind, MonitorStatus, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use tokio::net::TcpListener;

async fn create_account() -> laravel::Result<User> {
    create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await
}

async fn create_port_monitor(host: &str, port: i32) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "Database",
        kind: MonitorKind::Port,
        host: Some(host),
        port: Some(port),
        timeout_seconds: 5,
        down_confirmations: 1,
    })
    .await
}

async fn run_check(app: &Application, id: u64) -> laravel::Result<Monitor> {
    let monitor = Monitor::find_or_fail(id).await?;
    app.job(CheckMonitor { monitor }).await.assert_succeeded();
    Monitor::find_or_fail(id).await
}

fn port_form(host: &'static str, port: &'static str) -> Vec<(&'static str, &'static str)> {
    vec![
        ("name", "Database"),
        ("kind", "port"),
        ("host", host),
        ("port", port),
        ("interval_seconds", "60"),
        ("timeout_seconds", "10"),
        ("status_code_min", "200"),
        ("status_code_max", "399"),
        ("down_confirmations", "2"),
    ]
}

#[laravel::test]
async fn an_open_port_is_up_with_its_connect_time(app: Application) -> laravel::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = i32::from(listener.local_addr()?.port());
    let monitor = create_port_monitor("127.0.0.1", port).await?;

    let monitor = run_check(&app, monitor.id).await?;

    assert_eq!(monitor.status, Some(MonitorStatus::Up));
    let checks = Check::all().await?;
    assert!(checks[0].up);
    assert!(checks[0].latency_ms.is_some());
    assert_eq!(checks[0].status_code, None);

    Ok(())
}

#[laravel::test]
async fn a_closed_port_goes_down_with_the_reason(app: Application) -> laravel::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let port = i32::from(listener.local_addr()?.port());
    drop(listener);
    let monitor = create_port_monitor("127.0.0.1", port).await?;

    let monitor = run_check(&app, monitor.id).await?;

    assert_eq!(monitor.status, Some(MonitorStatus::Down));
    let cause = Incident::all().await?.remove(0).cause.unwrap_or_default();
    assert!(
        cause.starts_with(&format!("Could not connect to 127.0.0.1:{port}")),
        "{cause}"
    );

    Ok(())
}

#[laravel::test]
async fn an_unknown_host_goes_down_with_a_readable_reason(app: Application) -> laravel::Result<()> {
    let monitor = create_port_monitor("nothing-here.invalid", 5432).await?;

    run_check(&app, monitor.id).await?;

    let check = Check::all().await?.remove(0);
    assert!(!check.up);
    assert!(
        check
            .error
            .as_deref()
            .is_some_and(|error| error.starts_with("Could not connect to nothing-here.invalid:5432")),
        "{:?}",
        check.error
    );

    Ok(())
}

#[laravel::test]
async fn a_port_monitor_is_created_from_the_form(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let mut form = port_form(" DB.Example.com ", "5432");
    form.push(("url", "https://ignored.example.com"));

    app.post("/monitors").acting_as(&user).form(form).await;

    let monitor = Monitor::all().await?.remove(0);
    assert_eq!(monitor.kind, MonitorKind::Port);
    assert_eq!(monitor.host.as_deref(), Some("db.example.com"));
    assert_eq!(monitor.port, Some(5432));
    assert_eq!(monitor.url, None);
    assert_eq!(monitor.target(), "db.example.com:5432");

    Ok(())
}

#[laravel::test]
async fn host_and_port_are_validated(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let cases = [
        (port_form("", "5432"), "host"),
        (port_form("https://db.example.com", "5432"), "host"),
        (port_form("db example", "5432"), "host"),
        (port_form("db.example.com", ""), "port"),
        (port_form("db.example.com", "0"), "port"),
        (port_form("db.example.com", "70000"), "port"),
    ];

    for (form, field) in cases {
        app.post("/monitors")
            .acting_as(&user)
            .from("/monitors")
            .form(form)
            .await
            .assert_redirect_back_with_errors(&[field]);
    }

    assert!(Monitor::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn other_types_drop_the_host_and_port(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let form: Vec<_> = port_form("db.example.com", "5432")
        .into_iter()
        .map(|(name, value)| (name, if name == "kind" { "http" } else { value }))
        .chain([("url", "https://example.com")])
        .collect();

    app.post("/monitors").acting_as(&user).form(form).await;

    let monitor = Monitor::all().await?.remove(0);
    assert_eq!(monitor.kind, MonitorKind::Http);
    assert_eq!(monitor.host, None);
    assert_eq!(monitor.port, None);

    Ok(())
}

#[laravel::test]
async fn the_type_is_required(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let form: Vec<_> = port_form("db.example.com", "5432")
        .into_iter()
        .filter(|(name, _)| *name != "kind")
        .collect();

    app.post("/monitors")
        .acting_as(&user)
        .from("/monitors")
        .form(form)
        .await
        .assert_redirect_back_with_errors(&["kind"]);

    Ok(())
}
