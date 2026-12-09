use app::models::Monitor;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_monitor_is_created_with_database_defaults(_app: Application) -> laravel::Result<()> {
    let monitor = create!(Monitor {
        name: "Example",
        url: "https://example.com",
    })
    .await?;

    assert!(monitor.id > 0);
    assert_eq!(monitor.name, "Example");
    assert_eq!(monitor.url.as_deref(), Some("https://example.com"));
    assert_eq!(monitor.interval_seconds, 300);
    assert_eq!(monitor.timeout_seconds, 30);
    assert_eq!(monitor.status_code_min, 200);
    assert_eq!(monitor.status_code_max, 299);
    assert!(monitor.follow_redirects);
    assert_eq!(monitor.required_keyword, None);
    assert_eq!(monitor.forbidden_keyword, None);
    assert_eq!(monitor.min_body_bytes, None);
    assert_eq!(monitor.down_confirmations, 2);
    assert!(!monitor.paused);

    Ok(())
}

#[laravel::test]
async fn a_monitor_stores_its_optional_guards(_app: Application) -> laravel::Result<()> {
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://shop.example.com",
        required_keyword: "Add to cart",
        forbidden_keyword: "Fatal error",
        min_body_bytes: 2048,
    })
    .await?;

    let stored = Monitor::find_or_fail(monitor.id).await?;

    assert_eq!(stored.required_keyword.as_deref(), Some("Add to cart"));
    assert_eq!(stored.forbidden_keyword.as_deref(), Some("Fatal error"));
    assert_eq!(stored.min_body_bytes, Some(2048));

    Ok(())
}
