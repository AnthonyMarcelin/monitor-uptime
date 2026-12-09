use app::console::dispatch_due_expiry_checks;
use app::jobs::CheckCertificate;
use app::models::{Monitor, User};
use app::services::expiry_from_der;
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

async fn create_monitor(url: &str, check_ssl: bool) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "Example",
        url: url,
        check_ssl: check_ssl,
    })
    .await
}

async fn run(app: &Application, monitor: Monitor) -> laravel::Result<Monitor> {
    let id = monitor.id;
    app.job(CheckCertificate { monitor }).await.assert_succeeded();
    Monitor::find_or_fail(id).await
}

#[test]
fn the_expiry_date_is_read_from_the_certificate() {
    let der = include_bytes!("fixtures/example-test.der");

    assert_eq!(expiry_from_der(der), Some("2027-03-06T20:37:25Z".parse().unwrap()));
    assert_eq!(expiry_from_der(b"not a certificate"), None);
}

#[laravel::test]
async fn an_unreachable_server_stores_the_error(app: Application) -> laravel::Result<()> {
    let monitor = create_monitor("https://127.0.0.1:1", true).await?;

    let monitor = run(&app, monitor).await?;

    assert_eq!(monitor.ssl_expires_at, None);
    assert!(
        monitor
            .ssl_error
            .as_deref()
            .is_some_and(|error| error.starts_with("Could not connect to 127.0.0.1:1"))
    );
    assert!(monitor.ssl_checked_at.is_some());

    Ok(())
}

#[laravel::test]
async fn plain_http_and_disabled_monitors_are_skipped(app: Application) -> laravel::Result<()> {
    let http = create_monitor("http://127.0.0.1:1", true).await?;
    let disabled = create_monitor("https://127.0.0.1:1", false).await?;

    for monitor in [run(&app, http).await?, run(&app, disabled).await?] {
        assert_eq!(monitor.ssl_expires_at, None);
        assert_eq!(monitor.ssl_error, None);
        assert!(monitor.ssl_checked_at.is_some());
    }

    Ok(())
}

#[laravel::test]
async fn due_certificate_checks_are_queued_once_a_day(_app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let never = create_monitor("https://a.example.com", true).await?;
    let stale = create!(Monitor {
        name: "Stale",
        url: "https://b.example.com",
        ssl_checked_at: Some(Timestamp::now() - 25.hours()),
    })
    .await?;
    create!(Monitor {
        name: "Fresh",
        url: "https://c.example.com",
        ssl_checked_at: Some(Timestamp::now() - 2.hours()),
    })
    .await?;
    create!(Monitor {
        name: "Paused",
        url: "https://d.example.com",
        paused: true,
    })
    .await?;

    dispatch_due_expiry_checks().await?;

    queue.assert_pushed_times::<CheckCertificate>(2);
    queue.assert_pushed_where::<CheckCertificate>(|job| job.monitor.id == never.id);
    queue.assert_pushed_where::<CheckCertificate>(|job| job.monitor.id == stale.id);

    dispatch_due_expiry_checks().await?;
    queue.assert_pushed_times::<CheckCertificate>(2);

    Ok(())
}

fn edit_form(url: &'static str, check_ssl: &'static str) -> Vec<(&'static str, &'static str)> {
    vec![
        ("name", "Example"),
        ("kind", "http"),
        ("url", url),
        ("interval_seconds", "60"),
        ("timeout_seconds", "10"),
        ("status_code_min", "200"),
        ("status_code_max", "299"),
        ("down_confirmations", "2"),
        ("check_ssl", check_ssl),
    ]
}

#[laravel::test]
async fn changing_the_url_or_the_option_resets_the_certificate(app: Application) -> laravel::Result<()> {
    let user = create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await?;
    let checked = Timestamp::now() - 1.hours();
    let monitor = create!(Monitor {
        name: "Example",
        url: "https://example.com",
        ssl_expires_at: Some(checked + (60 * 24).hours()),
        ssl_checked_at: Some(checked),
    })
    .await?;
    let url = format!("/monitors/{}", monitor.id);

    app.put(&url)
        .acting_as(&user)
        .form(edit_form("https://example.com", "true"))
        .await
        .assert_redirect_to("/monitors");
    let kept = Monitor::find_or_fail(monitor.id).await?;
    assert!(kept.ssl_expires_at.is_some());
    assert!(kept.ssl_checked_at.is_some());

    app.put(&url)
        .acting_as(&user)
        .form(edit_form("https://shop.example.com", "true"))
        .await
        .assert_redirect_to("/monitors");
    let moved = Monitor::find_or_fail(monitor.id).await?;
    assert_eq!(moved.ssl_expires_at, None);
    assert_eq!(moved.ssl_checked_at, None);
    assert!(moved.check_ssl);

    app.put(&url)
        .acting_as(&user)
        .form(edit_form("https://shop.example.com", "false"))
        .await
        .assert_redirect_to("/monitors");
    assert!(!Monitor::find_or_fail(monitor.id).await?.check_ssl);

    Ok(())
}
