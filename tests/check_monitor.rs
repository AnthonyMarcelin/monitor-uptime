use app::jobs::CheckMonitor;
use app::models::{Check, Monitor};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

async fn create_monitor(follow_redirects: bool) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "Example",
        url: "https://example.com",
        follow_redirects: follow_redirects,
    })
    .await
}

async fn only_check() -> laravel::Result<Check> {
    let mut checks = Check::all().await?;
    assert_eq!(checks.len(), 1);

    Ok(checks.remove(0))
}

#[laravel::test]
async fn a_response_in_range_is_up(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("example.com", 200);
    let monitor = create_monitor(true).await?;

    app.job(CheckMonitor {
        monitor: monitor.clone(),
    })
    .await
    .assert_succeeded();

    http.assert_sent_count(1);
    let check = only_check().await?;
    assert_eq!(check.monitor_id, monitor.id);
    assert!(check.up);
    assert_eq!(check.status_code, Some(200));
    assert!(check.latency_ms.is_some());
    assert_eq!(check.error, None);

    Ok(())
}

#[laravel::test]
async fn a_response_out_of_range_is_down(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", 503);
    let monitor = create_monitor(true).await?;

    app.job(CheckMonitor { monitor }).await.assert_succeeded();

    let check = only_check().await?;
    assert!(!check.up);
    assert_eq!(check.status_code, Some(503));

    Ok(())
}

#[laravel::test]
async fn an_unfollowed_redirect_is_checked_against_the_range(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", 301);
    let monitor = create_monitor(false).await?;

    app.job(CheckMonitor { monitor }).await.assert_succeeded();

    let check = only_check().await?;
    assert!(!check.up);
    assert_eq!(check.status_code, Some(301));

    Ok(())
}

#[laravel::test]
async fn no_response_is_down_with_the_reason(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", client::failed_connection());
    let monitor = create_monitor(true).await?;

    app.job(CheckMonitor { monitor }).await.assert_succeeded();

    let check = only_check().await?;
    assert!(!check.up);
    assert_eq!(check.status_code, None);
    assert_eq!(check.latency_ms, None);
    assert!(check.error.is_some());

    Ok(())
}

#[laravel::test]
async fn an_out_of_range_status_gives_the_reason(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", 503);
    let monitor = create_monitor(true).await?;

    app.job(CheckMonitor { monitor }).await.assert_succeeded();

    assert_eq!(
        only_check().await?.error.as_deref(),
        Some("Status 503 is outside 200-299")
    );

    Ok(())
}

#[laravel::test]
async fn a_missing_required_keyword_is_down(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", "<h1>Maintenance</h1>");
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://example.com",
        required_keyword: Some("Add to cart"),
    })
    .await?;

    app.job(CheckMonitor { monitor }).await.assert_succeeded();

    let check = only_check().await?;
    assert!(!check.up);
    assert_eq!(check.status_code, Some(200));
    assert_eq!(check.error.as_deref(), Some("Keyword \"Add to cart\" not found"));

    Ok(())
}

#[laravel::test]
async fn a_present_required_keyword_is_up(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", "<button>Add to cart</button>");
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://example.com",
        required_keyword: Some("Add to cart"),
    })
    .await?;

    app.job(CheckMonitor { monitor }).await.assert_succeeded();

    assert!(only_check().await?.up);

    Ok(())
}

#[laravel::test]
async fn the_required_keyword_ignores_case(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", "<h2 class=\"uppercase\">Saint-Laurent-Médoc</h2>");
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://example.com",
        required_keyword: Some("SAINT-LAURENT-MÉDOC"),
    })
    .await?;

    app.job(CheckMonitor { monitor }).await.assert_succeeded();

    assert!(only_check().await?.up);

    Ok(())
}

#[laravel::test]
async fn the_forbidden_keyword_ignores_case(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", "FATAL ERROR: out of memory");
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://example.com",
        forbidden_keyword: Some("Fatal error"),
    })
    .await?;

    app.job(CheckMonitor { monitor }).await.assert_succeeded();

    let check = only_check().await?;
    assert!(!check.up);
    assert_eq!(check.error.as_deref(), Some("Forbidden keyword \"Fatal error\" found"));

    Ok(())
}

#[laravel::test]
async fn a_forbidden_keyword_is_down(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", "Fatal error: out of memory");
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://example.com",
        forbidden_keyword: Some("Fatal error"),
    })
    .await?;

    app.job(CheckMonitor { monitor }).await.assert_succeeded();

    let check = only_check().await?;
    assert!(!check.up);
    assert_eq!(check.error.as_deref(), Some("Forbidden keyword \"Fatal error\" found"));

    Ok(())
}

#[laravel::test]
async fn a_body_too_small_is_down(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", "tiny");
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://example.com",
        min_body_bytes: Some(500),
    })
    .await?;

    app.job(CheckMonitor { monitor }).await.assert_succeeded();

    let check = only_check().await?;
    assert!(!check.up);
    assert_eq!(check.error.as_deref(), Some("Body is 4 bytes, expected at least 500"));

    Ok(())
}

#[laravel::test]
async fn a_body_large_enough_is_up(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", "x".repeat(500));
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://example.com",
        min_body_bytes: Some(500),
    })
    .await?;

    app.job(CheckMonitor { monitor }).await.assert_succeeded();

    assert!(only_check().await?.up);

    Ok(())
}

#[laravel::test]
async fn the_status_is_judged_before_the_body(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", client::response().status(500).body("Fatal error"));
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://example.com",
        forbidden_keyword: Some("Fatal error"),
    })
    .await?;

    app.job(CheckMonitor { monitor }).await.assert_succeeded();

    assert_eq!(
        only_check().await?.error.as_deref(),
        Some("Status 500 is outside 200-299")
    );

    Ok(())
}
