use app::models::{Check, Incident, Monitor, User};
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

async fn create_account() -> laravel::Result<User> {
    create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await
}

async fn create_monitor(interval_seconds: i32) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "Example",
        url: "https://example.com",
        interval_seconds: interval_seconds,
    })
    .await
}

async fn check_at(monitor: &Monitor, checked_at: Timestamp, latency_ms: i32) -> laravel::Result<Check> {
    let check = create!(Check {
        monitor_id: monitor.id,
        checked_at: checked_at,
        up: true,
        status_code: Some(200),
        latency_ms: Some(latency_ms),
    })
    .await?;
    update!(Monitor::query().filter(
        Monitor::id.eq(monitor.id)
            & (Monitor::first_checked_at.is_null() | Monitor::first_checked_at.gt(checked_at))
    ) {
        first_checked_at: Some(checked_at),
    })
    .await?;

    Ok(check)
}

async fn incident(
    monitor: &Monitor,
    started_at: Timestamp,
    resolved_at: Option<Timestamp>,
) -> laravel::Result<Incident> {
    create!(Incident {
        monitor_id: monitor.id,
        started_at: started_at,
        resolved_at: resolved_at,
        cause: Some("Status 503 is outside 200-299"),
    })
    .await
}

fn start_of_day(timestamp: Timestamp) -> Timestamp {
    let second = timestamp.as_second();
    Timestamp::from_second(second - second.rem_euclid(86400)).expect("a valid timestamp")
}

#[laravel::test]
async fn an_unknown_monitor_is_not_found(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.get("/monitors/999").acting_as(&user).await.assert_not_found();

    Ok(())
}

#[laravel::test]
async fn the_page_shows_the_monitor_and_its_last_check(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor(60).await?;
    let now = Timestamp::now();
    check_at(&monitor, now - 2.minutes(), 100).await?;
    check_at(&monitor, now - 1.minutes(), 250).await?;

    app.get(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("monitor.name", "Example")
        .equals("last_check.latency_ms", 250)
        .equals("last_check.status_code", 200);

    Ok(())
}

#[laravel::test]
async fn a_monitor_never_checked_has_no_last_check(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor(60).await?;

    app.get(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("last_check", serde_json::Value::Null)
        .equals("uptimes.0.percent", serde_json::Value::Null)
        .has_count("incidents", 0);

    Ok(())
}

#[laravel::test]
async fn uptime_is_computed_for_four_periods(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor(60).await?;
    let now = Timestamp::now();
    check_at(&monitor, now - (40 * 24).hours(), 100).await?;
    let started_at = start_of_day(now) - (10 * 24).hours() + 6.hours();
    incident(&monitor, started_at, Some(started_at + 3.hours())).await?;

    app.get(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("uptimes", 4)
        .equals("uptimes.0.period", "24h")
        .equals("uptimes.0.percent", 100.0)
        .equals("uptimes.1.period", "7d")
        .equals("uptimes.1.incidents", 0)
        .equals("uptimes.1.mtbf_seconds", serde_json::Value::Null)
        .equals("uptimes.2.period", "30d")
        .equals("uptimes.2.incidents", 1)
        .equals("uptimes.2.downtime_seconds", 3 * 3600)
        .equals("uptimes.2.mtbf_seconds", 30 * 86_400 - 3 * 3600)
        .satisfies("uptimes.2.percent", |percent: f64| {
            (percent - (100.0 - 3.0 * 100.0 / (30.0 * 24.0))).abs() < 0.01
        })
        .equals("uptimes.3.period", "365d")
        .satisfies("uptimes.3.percent", |percent: f64| {
            (percent - (100.0 - 3.0 * 100.0 / (40.0 * 24.0))).abs() < 0.01
        });

    Ok(())
}

#[laravel::test]
async fn incidents_are_listed_newest_first(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor(60).await?;
    let now = Timestamp::now();
    incident(&monitor, now - 48.hours(), Some(now - 47.hours())).await?;
    incident(&monitor, now - 10.minutes(), None).await?;
    incident(&monitor, now - 5.hours(), Some(now - 4.hours())).await?;

    app.get(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("incidents", 3)
        .equals("incidents.0.resolved_at", serde_json::Value::Null)
        .equals("incidents.0.cause", "Status 503 is outside 200-299")
        .has("incidents.1.resolved_at")
        .missing("incidents.0.monitor");

    Ok(())
}

#[laravel::test]
async fn only_the_last_20_incidents_are_sent(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor(60).await?;
    let now = Timestamp::now();
    for hours in 1..=25 {
        incident(&monitor, now - (hours * 2).hours(), Some(now - (hours * 2 - 1).hours())).await?;
    }

    app.get(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("incidents", 20);

    Ok(())
}

#[laravel::test]
async fn latency_defaults_to_24_hours_with_its_stats(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor(60).await?;
    let now = Timestamp::now();
    check_at(&monitor, now - 3.minutes(), 100).await?;
    check_at(&monitor, now - 2.minutes(), 300).await?;
    check_at(&monitor, now - 30.hours(), 5000).await?;

    app.get(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("latency.period", "24h")
        .has_count("latency.points", 96)
        .equals("latency.average_ms", 200)
        .equals("latency.min_ms", 100)
        .equals("latency.max_ms", 300)
        .satisfies("latency.points", |points: Vec<serde_json::Value>| {
            points.iter().any(|point| point["status"] == "up")
        });

    Ok(())
}

#[laravel::test]
async fn latency_points_follow_the_period_and_the_check_interval(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let every_minute = create_monitor(60).await?;
    let every_five_minutes = create_monitor(300).await?;

    for (monitor, query, points) in [
        (&every_minute, "latency=1h", 60),
        (&every_five_minutes, "latency=1h", 12),
        (&every_minute, "latency=7d", 168),
        (&every_minute, "latency=30d", 120),
        (&every_minute, "latency=bogus", 96),
    ] {
        app.get(format!("/monitors/{}?{query}", monitor.id))
            .acting_as(&user)
            .await
            .assert_inertia()
            .has_count("latency.points", points);
    }

    Ok(())
}

#[laravel::test]
async fn an_incident_marks_its_latency_points_down(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor(60).await?;
    let now = Timestamp::now();
    incident(&monitor, now - 3.hours(), Some(now - 2.hours())).await?;

    app.get(format!("/monitors/{}", monitor.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .satisfies("latency.points", |points: Vec<serde_json::Value>| {
            let down = points.iter().filter(|point| point["status"] == "down").count();
            (4..=5).contains(&down)
        });

    Ok(())
}

#[laravel::test]
async fn changing_the_latency_period_reloads_only_the_chart(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor(60).await?;

    app.get(format!("/monitors/{}?latency=7d", monitor.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .reload_only(&["latency"])
        .await
        .has_count("latency.points", 168)
        .missing("uptimes")
        .missing("incidents")
        .missing("last_check");

    Ok(())
}
