use app::models::{Check, Incident, Monitor};
use app::uptime::Uptime;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, Unit};

const DAY: i64 = 86_400;

async fn monitor_checked_since(first_check_at: Timestamp) -> laravel::Result<Monitor> {
    let monitor = create!(Monitor {
        name: "Example",
        url: "https://example.com",
    })
    .await?;

    create!(Check {
        monitor_id: monitor.id,
        checked_at: first_check_at,
        up: true,
    })
    .await?;
    update!(Monitor::query().filter(
        Monitor::id.eq(monitor.id)
            & (Monitor::first_checked_at.is_null() | Monitor::first_checked_at.gt(first_check_at))
    ) {
        first_checked_at: Some(first_check_at),
    })
    .await?;

    Monitor::find_or_fail(monitor.id).await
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

fn assert_percent(uptime: &Uptime, expected: f64) {
    let percent = uptime.percent.expect("the period has data");
    assert!((percent - expected).abs() < 0.01, "expected {expected}, got {percent}");
}

fn yesterday() -> (Timestamp, Timestamp) {
    let to = (Timestamp::now() - 1.hours())
        .round(Unit::Microsecond)
        .expect("a recent time rounds");
    (to - DAY.seconds(), to)
}

#[laravel::test]
async fn a_monitor_never_checked_has_no_data(_app: Application) -> laravel::Result<()> {
    let monitor = create!(Monitor {
        name: "Example",
        url: "https://example.com",
    })
    .await?;
    let (from, to) = yesterday();

    let uptime = monitor.uptime(from, to).await?;

    assert_eq!(uptime.percent, None);
    assert_eq!(uptime.incidents, 0);
    assert_eq!(uptime.mtbf_seconds, None);

    Ok(())
}

#[laravel::test]
async fn a_period_without_incidents_is_fully_up(_app: Application) -> laravel::Result<()> {
    let (from, to) = yesterday();
    let monitor = monitor_checked_since(from - 1.hours()).await?;

    let uptime = monitor.uptime(from, to).await?;

    assert_percent(&uptime, 100.0);
    assert_eq!(uptime.downtime_seconds, 0);
    assert_eq!(uptime.mtbf_seconds, None);

    Ok(())
}

#[laravel::test]
async fn an_incident_inside_the_period_counts_in_full(_app: Application) -> laravel::Result<()> {
    let (from, to) = yesterday();
    let monitor = monitor_checked_since(from - 1.hours()).await?;
    let started_at = from + 6.hours();
    incident(&monitor, started_at, Some(started_at + 72.minutes())).await?;

    let uptime = monitor.uptime(from, to).await?;

    assert_percent(&uptime, 95.0);
    assert_eq!(uptime.incidents, 1);
    assert_eq!(uptime.downtime_seconds, 72 * 60);
    assert_eq!(uptime.mtbf_seconds, Some(DAY - 72 * 60));

    Ok(())
}

#[laravel::test]
async fn an_incident_across_the_start_counts_only_inside(_app: Application) -> laravel::Result<()> {
    let (from, to) = yesterday();
    let monitor = monitor_checked_since(from - 3.hours()).await?;
    incident(&monitor, from - 2.hours(), Some(from + 72.minutes())).await?;

    let uptime = monitor.uptime(from, to).await?;

    assert_percent(&uptime, 95.0);
    assert_eq!(uptime.downtime_seconds, 72 * 60);

    Ok(())
}

#[laravel::test]
async fn an_ongoing_incident_counts_until_now(_app: Application) -> laravel::Result<()> {
    let now = Timestamp::now();
    let from = now - DAY.seconds();
    let monitor = monitor_checked_since(from - 1.hours()).await?;
    incident(&monitor, now - 72.minutes(), None).await?;

    let uptime = monitor.uptime(from, now + 1.hours()).await?;

    assert_percent(&uptime, 95.0);
    assert_eq!(uptime.incidents, 1);

    Ok(())
}

#[laravel::test]
async fn time_before_the_first_check_is_not_counted(_app: Application) -> laravel::Result<()> {
    let (from, to) = yesterday();
    let monitor = monitor_checked_since(from + 12.hours()).await?;
    incident(&monitor, from + 18.hours(), Some(from + 18.hours() + 72.minutes())).await?;

    let uptime = monitor.uptime(from, to).await?;

    assert_percent(&uptime, 90.0);
    assert_eq!(uptime.mtbf_seconds, Some(12 * 3600 - 72 * 60));

    Ok(())
}

#[laravel::test]
async fn incidents_outside_the_period_are_ignored(_app: Application) -> laravel::Result<()> {
    let (from, to) = yesterday();
    let monitor = monitor_checked_since(from - 3.hours()).await?;
    incident(&monitor, from - 2.hours(), Some(from - 1.hours())).await?;

    let uptime = monitor.uptime(from, to).await?;

    assert_percent(&uptime, 100.0);
    assert_eq!(uptime.incidents, 0);

    Ok(())
}

#[laravel::test]
async fn mtbf_is_the_up_time_shared_between_failures(_app: Application) -> laravel::Result<()> {
    let (from, to) = yesterday();
    let monitor = monitor_checked_since(from - 1.hours()).await?;
    for hour in [2, 9, 17] {
        let started_at = from + hour.hours();
        incident(&monitor, started_at, Some(started_at + 20.minutes())).await?;
    }

    let uptime = monitor.uptime(from, to).await?;

    assert_eq!(uptime.incidents, 3);
    assert_eq!(uptime.downtime_seconds, 3600);
    assert_eq!(uptime.mtbf_seconds, Some((DAY - 3600) / 3));

    Ok(())
}
