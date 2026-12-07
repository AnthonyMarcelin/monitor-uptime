use app::jobs::CheckMonitor;
use app::models::{Check, DnsRecordType, Incident, Monitor, MonitorKind, MonitorStatus, User};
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

async fn create_dns_monitor(host: &str, expected: Option<&str>) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "Website DNS",
        kind: MonitorKind::Dns,
        host: Some(host),
        dns_record_type: Some(DnsRecordType::A),
        dns_expected: expected,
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

fn dns_form(host: &'static str, record_type: &'static str) -> Vec<(&'static str, &'static str)> {
    vec![
        ("name", "Website DNS"),
        ("kind", "dns"),
        ("host", host),
        ("dns_record_type", record_type),
        ("interval_seconds", "300"),
        ("timeout_seconds", "10"),
        ("status_code_min", "200"),
        ("status_code_max", "399"),
        ("down_confirmations", "2"),
    ]
}

#[laravel::test]
async fn a_name_with_a_record_is_up(app: Application) -> laravel::Result<()> {
    let monitor = create_dns_monitor("localhost", None).await?;

    let monitor = run_check(&app, monitor.id).await?;

    let check = Check::all().await?.remove(0);
    assert!(check.up, "{:?}", check.error);
    assert!(check.latency_ms.is_some());
    assert_eq!(monitor.status, Some(MonitorStatus::Up));

    Ok(())
}

#[laravel::test]
async fn matching_expected_values_keep_it_up(app: Application) -> laravel::Result<()> {
    let monitor = create_dns_monitor("localhost", Some(" 127.0.0.1 \n")).await?;

    let monitor = run_check(&app, monitor.id).await?;

    assert_eq!(monitor.status, Some(MonitorStatus::Up));

    Ok(())
}

#[laravel::test]
async fn changed_values_go_down_with_both_sides_in_the_cause(app: Application) -> laravel::Result<()> {
    let monitor = create_dns_monitor("localhost", Some("10.0.0.1")).await?;

    let monitor = run_check(&app, monitor.id).await?;

    assert_eq!(monitor.status, Some(MonitorStatus::Down));
    let cause = Incident::all().await?.remove(0).cause.unwrap_or_default();
    assert_eq!(cause, "Expected 10.0.0.1, got 127.0.0.1");

    Ok(())
}

#[laravel::test]
async fn a_missing_domain_goes_down_with_a_readable_reason(app: Application) -> laravel::Result<()> {
    let monitor = create_dns_monitor("nothing-here.invalid", None).await?;

    run_check(&app, monitor.id).await?;

    let check = Check::all().await?.remove(0);
    assert!(!check.up);
    assert_eq!(check.error.as_deref(), Some("nothing-here.invalid does not exist"));

    Ok(())
}

#[laravel::test]
async fn a_dns_monitor_is_created_from_the_form(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let mut form = dns_form(" Example.COM ", "mx");
    form.push(("dns_expected", "10 mail.example.com.\n\n  20 backup.example.com  \n"));
    form.push(("port", "25"));
    form.push(("url", "https://ignored.example.com"));

    app.post("/monitors")
        .acting_as(&user)
        .form(form)
        .await
        .assert_redirect_to("/monitors");

    let monitor = Monitor::all().await?.remove(0);
    assert_eq!(monitor.kind, MonitorKind::Dns);
    assert_eq!(monitor.host.as_deref(), Some("example.com"));
    assert_eq!(monitor.dns_record_type, Some(DnsRecordType::Mx));
    assert_eq!(
        monitor.dns_expected.as_deref(),
        Some("10 mail.example.com.\n20 backup.example.com")
    );
    assert_eq!(monitor.port, None);
    assert_eq!(monitor.url, None);
    assert_eq!(monitor.target(), "example.com");

    Ok(())
}

#[laravel::test]
async fn blank_expected_values_are_stored_as_none(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let mut form = dns_form("example.com", "a");
    form.push(("dns_expected", " \n "));

    app.post("/monitors").acting_as(&user).form(form).await;

    assert_eq!(Monitor::all().await?.remove(0).dns_expected, None);

    Ok(())
}

#[laravel::test]
async fn the_host_and_record_type_are_required(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let cases = [
        (dns_form("", "a"), "host"),
        (dns_form("https://example.com", "a"), "host"),
        (dns_form("example.com", ""), "dns_record_type"),
        (dns_form("example.com", "soa"), "dns_record_type"),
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
async fn switching_away_from_dns_clears_its_fields(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_dns_monitor("example.com", Some("93.184.216.34")).await?;

    app.put(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .form(vec![
            ("name", "Website"),
            ("kind", "http"),
            ("url", "https://example.com"),
            ("interval_seconds", "300"),
            ("timeout_seconds", "10"),
            ("status_code_min", "200"),
            ("status_code_max", "399"),
            ("down_confirmations", "2"),
        ])
        .await
        .assert_redirect_to("/monitors");

    let monitor = Monitor::find_or_fail(monitor.id).await?;
    assert_eq!(monitor.kind, MonitorKind::Http);
    assert_eq!(monitor.host, None);
    assert_eq!(monitor.dns_record_type, None);
    assert_eq!(monitor.dns_expected, None);

    Ok(())
}
