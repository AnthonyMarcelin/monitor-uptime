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
        .equals("monitors.0.uptime", serde_json::Value::Null);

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
        .satisfies("monitors.0.uptime", |percent: f64| {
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

#[laravel::test]
async fn the_period_defaults_to_the_last_24_hours(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    create_monitor().await?;

    app.get("/monitors")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("filters.period", "24h")
        .equals("filters.from", serde_json::Value::Null)
        .satisfies("monitors.0.bars.0", |bar: serde_json::Value| {
            seconds_between(&bar["starts_at"], &bar["ends_at"]) == 3600
        });

    Ok(())
}

#[laravel::test]
async fn the_last_7_days_use_28_bars_of_6_hours(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor().await?;
    check_at(&monitor, Timestamp::now() - 1.seconds(), 100).await?;

    app.get("/monitors?period=7d")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("filters.period", "7d")
        .has_count("monitors.0.bars", 28)
        .equals("monitors.0.bars.27.status", "up")
        .satisfies("monitors.0.bars.0", |bar: serde_json::Value| {
            seconds_between(&bar["starts_at"], &bar["ends_at"]) == 6 * 3600
        });

    Ok(())
}

#[laravel::test]
async fn the_last_30_days_use_daily_bars_and_their_own_uptime(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let monitor = create_monitor().await?;
    let now = Timestamp::now();
    check_at(&monitor, now - (40 * 24).hours(), 100).await?;
    let today = Timestamp::from_second(now.as_second() - now.as_second().rem_euclid(86400)).expect("a valid timestamp");
    let started_at = today - (10 * 24).hours() + 6.hours();
    create!(Incident {
        monitor_id: monitor.id,
        started_at: started_at,
        resolved_at: Some(started_at + 3.hours()),
        cause: Some("Timed out after 30 s"),
    })
    .await?;

    app.get("/monitors?period=30d")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("monitors.0.bars", 30)
        .satisfies("monitors.0.uptime", |percent: f64| {
            (percent - (100.0 - 3.0 * 100.0 / (30.0 * 24.0))).abs() < 0.01
        })
        .satisfies("monitors.0.bars", |bars: Vec<serde_json::Value>| {
            bars.iter().filter(|bar| bar["status"] == "down").count() == 1
        });

    Ok(())
}

#[laravel::test]
async fn a_custom_range_covers_whole_utc_days(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    create_monitor().await?;

    app.get("/monitors?period=custom&from=2026-11-01&to=2026-11-10")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("filters.period", "custom")
        .equals("filters.from", "2026-11-01")
        .equals("filters.to", "2026-11-10")
        .has_count("monitors.0.bars", 10)
        .equals("monitors.0.bars.0.starts_at", "2026-11-01T00:00:00Z")
        .equals("monitors.0.bars.9.ends_at", "2026-11-11T00:00:00Z");

    Ok(())
}

#[laravel::test]
async fn a_one_day_custom_range_uses_hourly_bars(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    create_monitor().await?;

    app.get("/monitors?period=custom&from=2026-11-05&to=2026-11-05")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("monitors.0.bars", 24);

    Ok(())
}

#[laravel::test]
async fn bad_period_values_fall_back_to_24_hours(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    create_monitor().await?;

    app.get("/monitors?period=bogus")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("filters.period", "24h")
        .has_count("monitors.0.bars", 24);

    app.get("/monitors?period=custom&from=2026-11-10&to=2026-11-01")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("monitors.0.bars", 24);

    app.get("/monitors?period=custom&from=yesterday")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("filters.from", serde_json::Value::Null)
        .has_count("monitors.0.bars", 24);

    Ok(())
}

fn seconds_between(start: &serde_json::Value, end: &serde_json::Value) -> i64 {
    let parse = |value: &serde_json::Value| {
        value
            .as_str()
            .and_then(|text| text.parse::<Timestamp>().ok())
            .expect("a timestamp")
    };

    parse(end).as_second() - parse(start).as_second()
}
