use app::console::{CHECK_RETENTION_DAYS, prune_checks};
use app::jobs::CheckMonitor;
use app::models::{Check, Incident, Monitor};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, Unit};

fn days_ago(days: i64) -> Timestamp {
    (Timestamp::now() - (days * 24).hours())
        .round(Unit::Microsecond)
        .expect("a recent time rounds")
}

async fn check(monitor: &Monitor, checked_at: Timestamp) -> laravel::Result<Check> {
    create!(Check {
        monitor_id: monitor.id,
        checked_at: checked_at,
        up: true,
    })
    .await
}

#[laravel::test]
async fn only_checks_past_the_retention_are_pruned(_app: Application) -> laravel::Result<()> {
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://shop.example.com",
    })
    .await?;
    check(&monitor, days_ago(CHECK_RETENTION_DAYS + 1)).await?;
    let kept = [
        check(&monitor, days_ago(CHECK_RETENTION_DAYS - 1)).await?,
        check(&monitor, Timestamp::now()).await?,
    ];

    prune_checks().await?;

    let mut remaining: Vec<u64> = Check::all().await?.into_iter().map(|check| check.id).collect();
    remaining.sort_unstable();
    assert_eq!(remaining, [kept[0].id, kept[1].id]);

    Ok(())
}

#[laravel::test]
async fn a_year_of_uptime_survives_the_prune(_app: Application) -> laravel::Result<()> {
    let started = days_ago(300);
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://shop.example.com",
        first_checked_at: Some(started),
    })
    .await?;
    check(&monitor, started).await?;
    check(&monitor, days_ago(1)).await?;
    create!(Incident {
        monitor_id: monitor.id,
        started_at: days_ago(200),
        resolved_at: Some(days_ago(200) + 6.hours()),
    })
    .await?;
    let (from, to) = (days_ago(365), Timestamp::now() - 1.hours());
    let before = monitor.uptime(from, to).await?;

    prune_checks().await?;

    let monitor = Monitor::find_or_fail(monitor.id).await?;
    assert_eq!(Check::all().await?.len(), 1);
    assert_eq!(monitor.first_checked_at, Some(started));
    assert_eq!(monitor.uptime(from, to).await?, before);
    assert_eq!(before.incidents, 1);
    assert_eq!(before.downtime_seconds, 6 * 3600);

    Ok(())
}

#[laravel::test]
async fn the_first_check_dates_the_monitor_once(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("shop.example.com", 200);
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://shop.example.com",
    })
    .await?;
    assert_eq!(monitor.first_checked_at, None);

    for _ in 0..2 {
        let monitor = Monitor::find_or_fail(monitor.id).await?;
        app.job(CheckMonitor { monitor }).await.assert_succeeded();
    }

    let checks = Check::all().await?;
    let first = checks.iter().map(|check| check.checked_at).min();
    assert_eq!(checks.len(), 2);
    assert_eq!(Monitor::find_or_fail(monitor.id).await?.first_checked_at, first);

    Ok(())
}
