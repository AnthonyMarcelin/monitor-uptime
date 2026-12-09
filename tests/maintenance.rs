use app::console::dispatch_due_checks;
use app::jobs::CheckMonitor;
use app::models::{MaintenanceKind, MaintenanceWindow, Monitor, MonitorKind};
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::{Date, Time, date, time};
use laravel::time::tz::TimeZone;

const SATURDAY: i16 = 1 << 5;
const SUNDAY: i16 = 1 << 6;

struct Schedule {
    kind: MaintenanceKind,
    timezone: &'static str,
    start_date: Option<Date>,
    start_time: Time,
    duration_minutes: i32,
    weekdays: i16,
    day_of_month: Option<i16>,
}

fn daily(start_time: Time, duration_minutes: i32) -> Schedule {
    Schedule {
        kind: MaintenanceKind::Daily,
        timezone: "Europe/Paris",
        start_date: None,
        start_time,
        duration_minutes,
        weekdays: 0,
        day_of_month: None,
    }
}

async fn window(schedule: Schedule) -> laravel::Result<MaintenanceWindow> {
    create!(MaintenanceWindow {
        name: "Updates",
        kind: schedule.kind,
        timezone: schedule.timezone,
        start_date: schedule.start_date,
        start_time: schedule.start_time,
        duration_minutes: schedule.duration_minutes,
        weekdays: schedule.weekdays,
        day_of_month: schedule.day_of_month,
    })
    .await
}

fn at(instant: &str) -> Timestamp {
    instant.parse().expect("a valid timestamp")
}

#[laravel::test]
async fn a_daily_window_follows_local_time(_app: Application) -> laravel::Result<()> {
    let window = window(daily(time(2, 0, 0, 0), 120)).await?;

    assert_eq!(window.active_until(at("2026-12-06T00:59:00Z")), None);
    assert_eq!(
        window.active_until(at("2026-12-06T01:00:00Z")),
        Some(at("2026-12-06T03:00:00Z"))
    );
    assert_eq!(
        window.active_until(at("2026-12-06T02:59:59Z")),
        Some(at("2026-12-06T03:00:00Z"))
    );
    assert_eq!(window.active_until(at("2026-12-06T03:00:00Z")), None);

    Ok(())
}

#[laravel::test]
async fn summer_time_shifts_the_window_in_utc(_app: Application) -> laravel::Result<()> {
    let window = window(daily(time(2, 0, 0, 0), 60)).await?;

    assert_eq!(
        window.active_until(at("2027-07-01T00:30:00Z")),
        Some(at("2027-07-01T01:00:00Z"))
    );
    assert_eq!(window.active_until(at("2027-07-01T01:30:00Z")), None);

    Ok(())
}

#[laravel::test]
async fn a_window_can_run_past_midnight(_app: Application) -> laravel::Result<()> {
    let window = window(daily(time(23, 0, 0, 0), 120)).await?;

    assert_eq!(
        window.active_until(at("2026-12-06T23:30:00Z")),
        Some(at("2026-12-07T00:00:00Z"))
    );

    Ok(())
}

#[laravel::test]
async fn a_start_time_skipped_by_the_clock_change_moves_later(_app: Application) -> laravel::Result<()> {
    let window = window(daily(time(2, 30, 0, 0), 60)).await?;

    assert_eq!(window.active_until(at("2027-03-28T00:45:00Z")), None);
    assert_eq!(
        window.active_until(at("2027-03-28T01:45:00Z")),
        Some(at("2027-03-28T02:30:00Z"))
    );

    Ok(())
}

#[laravel::test]
async fn a_weekly_window_runs_on_the_checked_days(_app: Application) -> laravel::Result<()> {
    let window = window(Schedule {
        kind: MaintenanceKind::Weekly,
        weekdays: SATURDAY | SUNDAY,
        ..daily(time(10, 0, 0, 0), 60)
    })
    .await?;

    assert!(window.active_until(at("2026-12-05T09:30:00Z")).is_some());
    assert!(window.active_until(at("2026-12-06T09:30:00Z")).is_some());
    assert!(window.active_until(at("2026-12-07T09:30:00Z")).is_none());

    Ok(())
}

#[laravel::test]
async fn a_monthly_window_skips_months_without_its_day(_app: Application) -> laravel::Result<()> {
    let window = window(Schedule {
        kind: MaintenanceKind::Monthly,
        day_of_month: Some(31),
        ..daily(time(4, 0, 0, 0), 60)
    })
    .await?;

    assert!(window.active_until(at("2027-02-28T03:30:00Z")).is_none());
    assert!(window.active_until(at("2027-03-31T02:30:00Z")).is_some());
    assert!(window.active_until(at("2027-03-30T02:30:00Z")).is_none());

    Ok(())
}

#[laravel::test]
async fn a_one_off_window_only_runs_on_its_date(_app: Application) -> laravel::Result<()> {
    let window = window(Schedule {
        kind: MaintenanceKind::Once,
        start_date: Some(date(2026, 12, 24)),
        ..daily(time(22, 0, 0, 0), 180)
    })
    .await?;

    assert_eq!(
        window.active_until(at("2026-12-24T23:30:00Z")),
        Some(at("2026-12-25T00:00:00Z"))
    );
    assert!(window.active_until(at("2026-12-25T21:30:00Z")).is_none());

    Ok(())
}

#[laravel::test]
async fn a_long_window_is_found_days_after_it_started(_app: Application) -> laravel::Result<()> {
    let window = window(Schedule {
        kind: MaintenanceKind::Once,
        start_date: Some(date(2026, 12, 24)),
        ..daily(time(0, 0, 0, 0), 3 * 24 * 60)
    })
    .await?;

    assert_eq!(
        window.active_until(at("2026-12-26T12:00:00Z")),
        Some(at("2026-12-26T23:00:00Z"))
    );

    Ok(())
}

async fn window_running_now(monitors: &[&Monitor]) -> laravel::Result<(MaintenanceWindow, Timestamp)> {
    let started = Timestamp::now() - 10.minutes();
    let window = window(Schedule {
        timezone: "UTC",
        ..daily(started.to_zoned_datetime(TimeZone::UTC).time(), 60)
    })
    .await?;
    let ids: Vec<u64> = monitors.iter().map(|monitor| monitor.id).collect();
    window.monitors().sync(&ids).await?;

    let end = window.active_until(Timestamp::now()).expect("the window is running");

    Ok((window, end))
}

#[laravel::test]
async fn monitors_in_maintenance_are_not_checked_until_it_ends(_app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let shop = create!(Monitor {
        name: "Shop",
        url: "https://shop.example.com",
    })
    .await?;
    let blog = create!(Monitor {
        name: "Blog",
        url: "https://blog.example.com",
    })
    .await?;
    let (_window, end) = window_running_now(&[&shop]).await?;

    dispatch_due_checks().await?;

    queue.assert_pushed_times::<CheckMonitor>(1);
    queue.assert_pushed_where::<CheckMonitor>(|job| job.monitor.id == blog.id);
    assert_eq!(Monitor::find_or_fail(shop.id).await?.next_check_at, Some(end));

    Ok(())
}

#[laravel::test]
async fn a_heartbeat_gets_its_grace_period_after_maintenance(_app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let backup = create!(Monitor {
        name: "Backups",
        kind: MonitorKind::Heartbeat,
        heartbeat_token: Some("backup-token"),
        grace_seconds: 600,
        next_check_at: Some(Timestamp::now() - 1.minutes()),
    })
    .await?;
    let (_window, end) = window_running_now(&[&backup]).await?;

    dispatch_due_checks().await?;

    queue.assert_nothing_pushed();
    assert_eq!(
        Monitor::find_or_fail(backup.id).await?.next_check_at,
        Some(end + 600.seconds())
    );

    Ok(())
}
