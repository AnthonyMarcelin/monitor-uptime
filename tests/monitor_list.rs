use app::models::{Check, Incident, Monitor, User};
use laravel::model::create;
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

async fn create_monitor() -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "Example",
        url: "https://example.com",
    })
    .await
}

fn current_hour() -> Timestamp {
    let second = Timestamp::now().as_second();
    Timestamp::from_second(second - second.rem_euclid(3600)).expect("a valid timestamp")
}

async fn check_at(monitor: &Monitor, checked_at: Timestamp, latency_ms: i32) -> laravel::Result<Check> {
    create!(Check {
        monitor_id: monitor.id,
        checked_at: checked_at,
        up: true,
        status_code: Some(200),
        latency_ms: Some(latency_ms),
    })
    .await
}

#[laravel::test]
async fn each_monitor_has_twenty_four_hourly_bars(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    create_monitor().await?;

    app.get("/monitors")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("monitors.0.bars", 24)
        .equals("monitors.0.name", "Example")
        .equals("monitors.0.bars.0.status", "no_data")
        .equals("monitors.0.bars.23.status", "no_data")
        .equals("monitors.0.uptime_24h", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn checks_without_incidents_make_up_bars(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor().await?;
    let hour = current_hour();
    check_at(&monitor, hour + 1.seconds(), 100).await?;
    check_at(&monitor, hour + 2.seconds(), 300).await?;

    app.get("/monitors")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("monitors.0.bars.23.status", "up")
        .equals("monitors.0.bars.23.latency_ms", 200)
        .equals("monitors.0.bars.22.status", "no_data")
        .equals("monitors.0.bars.22.latency_ms", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn an_incident_makes_its_hours_down(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor().await?;
    let hour = current_hour();
    check_at(&monitor, hour - 26.hours(), 100).await?;
    let started_at = hour - 3.hours() + 50.minutes();
    create!(Incident {
        monitor_id: monitor.id,
        started_at: started_at,
        resolved_at: Some(started_at + 20.minutes()),
        cause: Some("Status 503 is outside 200-299"),
    })
    .await?;

    app.get("/monitors")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("monitors.0.bars.19.status", "no_data")
        .equals("monitors.0.bars.20.status", "down")
        .equals("monitors.0.bars.21.status", "down")
        .equals("monitors.0.bars.22.status", "no_data")
        .satisfies("monitors.0.uptime_24h", |percent: f64| {
            (percent - (100.0 - 20.0 * 60.0 / 864.0)).abs() < 0.01
        });

    Ok(())
}

#[laravel::test]
async fn a_failed_check_without_incident_does_not_paint_the_bar_red(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor().await?;
    create!(Check {
        monitor_id: monitor.id,
        checked_at: current_hour() + 1.seconds(),
        up: false,
        error: Some("Connection reset by peer"),
    })
    .await?;

    app.get("/monitors")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("monitors.0.bars.23.status", "up");

    Ok(())
}

#[laravel::test]
async fn the_status_fields_reach_the_page(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    create_monitor().await?;

    app.get("/monitors")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has("monitors.0.status")
        .has("monitors.0.status_changed_at")
        .has("monitors.0.paused")
        .missing("monitors.0.incidents");

    Ok(())
}
