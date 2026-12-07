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

async fn create_monitor(name: &str, paused: bool) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: name,
        url: "https://example.com",
        paused: paused,
    })
    .await
}

async fn checked_since(monitor: &Monitor, checked_at: Timestamp) -> laravel::Result<Check> {
    let check = create!(Check {
        monitor_id: monitor.id,
        checked_at: checked_at,
        up: true,
        status_code: Some(200),
        latency_ms: Some(100),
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
        cause: Some("Timed out after 30 s"),
    })
    .await
}

#[laravel::test]
async fn the_overview_averages_monitors_with_data(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let now = Timestamp::now();
    let healthy = create_monitor("Healthy", false).await?;
    let flaky = create_monitor("Flaky", false).await?;
    create_monitor("Never checked", false).await?;
    checked_since(&healthy, now - 30.hours()).await?;
    checked_since(&flaky, now - 30.hours()).await?;
    let started_at = now - 10.hours();
    incident(&flaky, started_at, Some(started_at + 6.hours())).await?;

    app.get("/monitors")
        .acting_as(&user)
        .await
        .assert_inertia()
        .satisfies("overview.uptime", |percent: f64| (percent - 87.5).abs() < 0.01)
        .equals("overview.incidents", 1)
        .equals("overview.downtime_seconds", 6 * 3600);

    Ok(())
}

#[laravel::test]
async fn paused_monitors_stay_out_of_the_overview(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let now = Timestamp::now();
    let healthy = create_monitor("Healthy", false).await?;
    let paused = create_monitor("Paused", true).await?;
    checked_since(&healthy, now - 30.hours()).await?;
    checked_since(&paused, now - 30.hours()).await?;
    incident(&paused, now - 10.hours(), Some(now - 4.hours())).await?;

    app.get("/monitors")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("overview.uptime", 100.0)
        .equals("overview.incidents", 0)
        .equals("overview.downtime_seconds", 0);

    Ok(())
}

#[laravel::test]
async fn the_overview_has_no_uptime_without_checks(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    create_monitor("Never checked", false).await?;

    app.get("/monitors")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("overview.uptime", serde_json::Value::Null)
        .equals("overview.incidents", 0);

    Ok(())
}

#[laravel::test]
async fn the_overview_follows_the_selected_period(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let now = Timestamp::now();
    let monitor = create_monitor("Flaky", false).await?;
    checked_since(&monitor, now - (40 * 24).hours()).await?;
    let started_at = now - (5 * 24).hours();
    incident(&monitor, started_at, Some(started_at + 2.hours())).await?;

    app.get("/monitors")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("overview.incidents", 0);

    app.get("/monitors?period=7d")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("overview.incidents", 1)
        .equals("overview.downtime_seconds", 2 * 3600);

    Ok(())
}

#[laravel::test]
async fn latest_incidents_carry_their_monitor_with_the_ongoing_one_first(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let now = Timestamp::now();
    let blog = create_monitor("Blog", false).await?;
    let shop = create_monitor("Shop", false).await?;
    incident(&blog, now - 5.hours(), None).await?;
    incident(&shop, now - 1.hours(), Some(now - 30.minutes())).await?;

    app.get("/monitors")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("latest_incidents", 2)
        .equals("latest_incidents.0.monitor.name", "Blog")
        .equals("latest_incidents.0.resolved_at", serde_json::Value::Null)
        .equals("latest_incidents.1.monitor.name", "Shop");

    Ok(())
}

#[laravel::test]
async fn only_the_8_latest_incidents_are_sent(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let now = Timestamp::now();
    let monitor = create_monitor("Flaky", false).await?;
    for hours in 1..=10 {
        incident(&monitor, now - (hours * 2).hours(), Some(now - (hours * 2 - 1).hours())).await?;
    }

    app.get("/monitors")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("latest_incidents", 8)
        .satisfies("latest_incidents.0.started_at", |started_at: String| {
            started_at.parse::<Timestamp>().is_ok_and(|at| at > now - 3.hours())
        });

    Ok(())
}
