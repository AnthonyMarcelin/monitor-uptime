use app::console::dispatch_due_expiry_checks;
use app::jobs::CheckDomain;
use app::models::{Monitor, User};
use laravel::http::client::{self, HttpFake};
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

fn registries() -> HttpFake {
    client::fake()
        .with(
            "data.iana.org/rdap/dns.json",
            json!({
                "services": [
                    [["com", "net"], ["http://rdap.verisign.test/com/v1/", "https://rdap.verisign.test/com/v1/"]],
                    [["de"], ["https://rdap.denic.test"]],
                    [["io"], ["https://rdap.broken.test/"]]
                ]
            }),
        )
        .with(
            "rdap.verisign.test/com/v1/domain/example.com",
            json!({
                "ldhName": "EXAMPLE.COM",
                "events": [
                    { "eventAction": "registration", "eventDate": "1995-08-14T04:00:00Z" },
                    { "eventAction": "expiration", "eventDate": "2027-08-13T04:00:00Z" }
                ]
            }),
        )
        .with(
            "rdap.verisign.test/com/v1/domain/example.net",
            json!({ "events": [{ "eventAction": "expiration", "eventDate": "2028-01-02T03:04:05Z" }] }),
        )
        .with("rdap.verisign.test/*", 404)
        .with(
            "rdap.denic.test/domain/example.de",
            json!({ "events": [{ "eventAction": "last changed", "eventDate": "2024-01-01T00:00:00Z" }] }),
        )
        .with("rdap.broken.test/*", 503)
}

async fn create_monitor(url: &str) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "Example",
        url: url,
    })
    .await
}

async fn run(app: &Application, monitor: Monitor) -> laravel::Result<Monitor> {
    let id = monitor.id;
    app.job(CheckDomain { monitor }).await.assert_succeeded();
    Monitor::find_or_fail(id).await
}

#[laravel::test]
async fn the_registered_domain_is_found_from_a_subdomain(app: Application) -> laravel::Result<()> {
    let http = registries();
    let monitor = create_monitor("https://www.shop.example.com/cart").await?;

    let monitor = run(&app, monitor).await?;

    assert_eq!(monitor.domain_expires_at, Some("2027-08-13T04:00:00Z".parse().unwrap()));
    assert_eq!(monitor.domain_error, None);
    assert!(monitor.domain_checked_at.is_some());
    http.assert_sent(|request| request.url().ends_with("/domain/shop.example.com"));
    http.assert_not_sent(|request| request.url().starts_with("http://rdap"));

    Ok(())
}

#[laravel::test]
async fn the_server_list_is_downloaded_once(app: Application) -> laravel::Result<()> {
    let http = registries();
    let com = create_monitor("https://example.com").await?;
    let net = create_monitor("https://example.net").await?;

    let com = run(&app, com).await?;
    let net = run(&app, net).await?;

    assert!(com.domain_expires_at.is_some());
    assert_eq!(net.domain_expires_at, Some("2028-01-02T03:04:05Z".parse().unwrap()));
    http.assert_sent_count(5);

    Ok(())
}

#[laravel::test]
async fn registry_problems_are_stored_as_errors(app: Application) -> laravel::Result<()> {
    let _http = registries();
    let cases = [
        ("https://example.zz", "No RDAP server is known for .zz"),
        ("https://example.de", "The .de registry does not publish expiry dates"),
        ("https://unknown.com", "unknown.com was not found in the .com registry"),
        (
            "https://example.io",
            "https://rdap.broken.test/ answered 503 Service Unavailable",
        ),
    ];

    for (url, error) in cases {
        let monitor = run(&app, create_monitor(url).await?).await?;

        assert_eq!(monitor.domain_expires_at, None, "{url}");
        assert_eq!(monitor.domain_error.as_deref(), Some(error), "{url}");
    }

    Ok(())
}

#[laravel::test]
async fn ip_addresses_and_disabled_monitors_are_skipped(app: Application) -> laravel::Result<()> {
    let http = registries();
    let ip = create_monitor("https://203.0.113.10").await?;
    let disabled = create!(Monitor {
        name: "Disabled",
        url: "https://example.com",
        check_domain: false,
    })
    .await?;

    for monitor in [run(&app, ip).await?, run(&app, disabled).await?] {
        assert_eq!(monitor.domain_expires_at, None);
        assert_eq!(monitor.domain_error, None);
        assert!(monitor.domain_checked_at.is_some());
    }
    http.assert_sent_count(0);

    Ok(())
}

#[laravel::test]
async fn due_domain_checks_are_queued_once_a_day(_app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let never = create_monitor("https://example.com").await?;
    create!(Monitor {
        name: "Fresh",
        url: "https://example.net",
        domain_checked_at: Some(Timestamp::now() - 2.hours()),
    })
    .await?;

    dispatch_due_expiry_checks().await?;
    dispatch_due_expiry_checks().await?;

    queue.assert_pushed_times::<CheckDomain>(1);
    queue.assert_pushed_where::<CheckDomain>(|job| job.monitor.id == never.id);

    Ok(())
}

#[laravel::test]
async fn changing_the_url_resets_the_domain(app: Application) -> laravel::Result<()> {
    let user = create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await?;
    let monitor = create!(Monitor {
        name: "Example",
        url: "https://example.com",
        domain_expires_at: Some(Timestamp::now() + 1000.hours()),
        domain_checked_at: Some(Timestamp::now()),
    })
    .await?;

    app.put(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .form([
            ("name", "Example"),
            ("kind", "http"),
            ("url", "https://example.net"),
            ("interval_seconds", "60"),
            ("timeout_seconds", "10"),
            ("status_code_min", "200"),
            ("status_code_max", "299"),
            ("down_confirmations", "2"),
            ("check_domain", "true"),
        ])
        .await
        .assert_redirect_to("/monitors");

    let monitor = Monitor::find_or_fail(monitor.id).await?;
    assert_eq!(monitor.domain_expires_at, None);
    assert_eq!(monitor.domain_checked_at, None);
    assert!(monitor.check_domain);

    Ok(())
}
