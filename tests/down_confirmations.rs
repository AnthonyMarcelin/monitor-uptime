use app::jobs::CheckMonitor;
use app::models::{Monitor, MonitorStatus};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

async fn create_monitor(down_confirmations: i16) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "Example",
        url: "https://example.com",
        down_confirmations: down_confirmations,
        next_check_at: Some(Timestamp::now() + 5.minutes()),
    })
    .await
}

async fn run_check(app: &Application, id: u64) -> laravel::Result<Monitor> {
    let monitor = Monitor::find_or_fail(id).await?;
    app.job(CheckMonitor { monitor }).await.assert_succeeded();
    Monitor::find_or_fail(id).await
}

#[laravel::test]
async fn a_first_successful_check_sets_the_status_up(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", 200);
    let monitor = create_monitor(2).await?;
    assert_eq!(monitor.status, None);

    let monitor = run_check(&app, monitor.id).await?;

    assert_eq!(monitor.status, Some(MonitorStatus::Up));
    assert_eq!(monitor.failure_streak, 0);
    assert!(monitor.status_changed_at.is_some());

    Ok(())
}

#[laravel::test]
async fn two_failures_in_a_row_mark_the_monitor_down(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", client::sequence().push(200).push(500).push(500));
    let monitor = create_monitor(2).await?;

    run_check(&app, monitor.id).await?;
    let after_one = run_check(&app, monitor.id).await?;
    assert_eq!(after_one.status, Some(MonitorStatus::Up));
    assert_eq!(after_one.failure_streak, 1);

    let after_two = run_check(&app, monitor.id).await?;
    assert_eq!(after_two.status, Some(MonitorStatus::Down));
    assert_eq!(after_two.failure_streak, 2);
    assert!(after_two.status_changed_at > after_one.status_changed_at);

    Ok(())
}

#[laravel::test]
async fn a_single_failure_followed_by_a_success_stays_up(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with(
        "example.com",
        client::sequence().push(200).push(client::failed_connection()).push(200),
    );
    let monitor = create_monitor(2).await?;

    let first = run_check(&app, monitor.id).await?;
    run_check(&app, monitor.id).await?;
    let recovered = run_check(&app, monitor.id).await?;

    assert_eq!(recovered.status, Some(MonitorStatus::Up));
    assert_eq!(recovered.failure_streak, 0);
    assert_eq!(recovered.status_changed_at, first.status_changed_at);

    Ok(())
}

#[laravel::test]
async fn a_success_after_down_brings_the_monitor_back_up(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", client::sequence().push(500).push(200));
    let monitor = create_monitor(1).await?;

    let down = run_check(&app, monitor.id).await?;
    assert_eq!(down.status, Some(MonitorStatus::Down));

    let up = run_check(&app, monitor.id).await?;
    assert_eq!(up.status, Some(MonitorStatus::Up));
    assert_eq!(up.failure_streak, 0);
    assert!(up.status_changed_at > down.status_changed_at);

    Ok(())
}

#[laravel::test]
async fn one_confirmation_marks_the_monitor_down_at_once(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", 500);
    let monitor = create_monitor(1).await?;

    let monitor = run_check(&app, monitor.id).await?;

    assert_eq!(monitor.status, Some(MonitorStatus::Down));

    Ok(())
}

#[laravel::test]
async fn an_unconfirmed_failure_is_rechecked_in_thirty_seconds(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", 500);
    let monitor = create_monitor(2).await?;

    let before = Timestamp::now();
    let monitor = run_check(&app, monitor.id).await?;

    assert_eq!(monitor.status, None);
    assert_eq!(monitor.failure_streak, 1);
    let next = monitor.next_check_at.expect("a recheck is planned");
    assert!(next >= before + 30.seconds());
    assert!(next <= Timestamp::now() + 30.seconds());

    Ok(())
}

#[laravel::test]
async fn a_confirmed_down_keeps_the_normal_interval(app: Application) -> laravel::Result<()> {
    let _http = client::fake().with("example.com", 500);
    let monitor = create_monitor(1).await?;
    let planned = monitor.next_check_at;

    let monitor = run_check(&app, monitor.id).await?;

    assert_eq!(monitor.status, Some(MonitorStatus::Down));
    assert_eq!(monitor.next_check_at, planned);

    Ok(())
}
