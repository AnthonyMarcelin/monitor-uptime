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
