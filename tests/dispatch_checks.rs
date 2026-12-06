use app::console::dispatch_due_checks;
use app::jobs::CheckMonitor;
use app::models::Monitor;
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

#[laravel::test]
async fn due_monitors_are_queued_and_rescheduled(_app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let never_checked = create!(Monitor {
        name: "Never checked",
        url: "https://a.example.com",
        interval_seconds: 60,
    })
    .await?;
    let overdue = create!(Monitor {
        name: "Overdue",
        url: "https://b.example.com",
        next_check_at: Some(Timestamp::now() - 5.seconds()),
    })
    .await?;

    let before = Timestamp::now();
    dispatch_due_checks().await?;

    queue.assert_pushed_times::<CheckMonitor>(2);
    queue.assert_pushed_where::<CheckMonitor>(|job| job.monitor.id == never_checked.id);
    queue.assert_pushed_where::<CheckMonitor>(|job| job.monitor.id == overdue.id);

    let rescheduled = Monitor::find_or_fail(never_checked.id).await?;
    let next = rescheduled.next_check_at.expect("next check time is set");
    assert!(next >= before + 59.seconds());
    assert!(next <= Timestamp::now() + 61.seconds());

    Ok(())
}

#[laravel::test]
async fn paused_and_not_yet_due_monitors_are_skipped(_app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    create!(Monitor {
        name: "Paused",
        url: "https://a.example.com",
        paused: true,
    })
    .await?;
    create!(Monitor {
        name: "Later",
        url: "https://b.example.com",
        next_check_at: Some(Timestamp::now() + 1.minutes()),
    })
    .await?;

    dispatch_due_checks().await?;

    queue.assert_nothing_pushed();

    Ok(())
}

#[laravel::test]
async fn a_monitor_is_not_queued_twice_in_a_row(_app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    create!(Monitor {
        name: "Example",
        url: "https://example.com",
    })
    .await?;

    dispatch_due_checks().await?;
    dispatch_due_checks().await?;

    queue.assert_pushed_times::<CheckMonitor>(1);

    Ok(())
}
