use app::models::{Monitor, MonitorGroup, MonitorKind, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, Unit};

async fn create_account() -> laravel::Result<User> {
    create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await
}

async fn create_monitor(name: &str) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: name,
        url: "https://example.com",
    })
    .await
}

fn bulk_form(action: &str, ids: &[u64]) -> Vec<(String, String)> {
    let mut form = vec![("action".to_string(), action.to_string())];

    for (index, id) in ids.iter().enumerate() {
        form.push((format!("monitor_ids[{index}]"), id.to_string()));
    }

    form
}

#[laravel::test]
async fn guests_cannot_run_bulk_actions(app: Application) -> laravel::Result<()> {
    let shop = create_monitor("Shop").await?;

    app.post("/monitors/bulk")
        .form(bulk_form("delete", &[shop.id]))
        .await
        .assert_redirect_to("/login");

    assert_eq!(Monitor::all().await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn selected_monitors_are_paused_and_others_left_alone(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let shop = create_monitor("Shop").await?;
    let blog = create_monitor("Blog").await?;
    let api = create_monitor("API").await?;

    app.post("/monitors/bulk")
        .acting_as(&user)
        .from("/monitors")
        .form(bulk_form("pause", &[shop.id, blog.id]))
        .await
        .assert_redirect_to("/monitors");

    assert!(Monitor::find_or_fail(shop.id).await?.paused);
    assert!(Monitor::find_or_fail(blog.id).await?.paused);
    assert!(!Monitor::find_or_fail(api.id).await?.paused);

    Ok(())
}

#[laravel::test]
async fn resumed_monitors_are_checked_on_the_next_run(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let shop = create!(Monitor {
        name: "Shop",
        url: "https://shop.example.com",
        paused: true,
        failure_streak: 2,
        next_check_at: Some(Timestamp::now() + 1.hours()),
    })
    .await?;

    app.post("/monitors/bulk")
        .acting_as(&user)
        .from("/monitors")
        .form(bulk_form("resume", &[shop.id]))
        .await
        .assert_redirect_to("/monitors");

    let shop = Monitor::find_or_fail(shop.id).await?;
    assert!(!shop.paused);
    assert_eq!(shop.failure_streak, 0);
    assert_eq!(shop.next_check_at, None);

    Ok(())
}

#[laravel::test]
async fn a_resumed_heartbeat_gets_a_full_period_again(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let backup = create!(Monitor {
        name: "Backups",
        kind: MonitorKind::Heartbeat,
        heartbeat_token: Some("backup-token"),
        interval_seconds: 3600,
        grace_seconds: 600,
        paused: true,
        next_check_at: Some(Timestamp::now() - 168.hours()),
    })
    .await?;
    let before = Timestamp::now();

    app.post("/monitors/bulk")
        .acting_as(&user)
        .from("/monitors")
        .form(bulk_form("resume", &[backup.id]))
        .await;

    let backup = Monitor::find_or_fail(backup.id).await?;
    assert!(!backup.paused);
    let deadline = backup.next_check_at.expect("a deadline");
    assert!(deadline >= before + 4200.seconds());
    assert!(deadline <= Timestamp::now() + 4200.seconds());

    Ok(())
}

#[laravel::test]
async fn resuming_leaves_running_monitors_untouched(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let next_check_at = Some((Timestamp::now() + 5.minutes()).round(Unit::Microsecond)?);
    let shop = create!(Monitor {
        name: "Shop",
        url: "https://shop.example.com",
        failure_streak: 1,
        next_check_at: next_check_at,
    })
    .await?;

    app.post("/monitors/bulk")
        .acting_as(&user)
        .from("/monitors")
        .form(bulk_form("resume", &[shop.id]))
        .await;

    let shop = Monitor::find_or_fail(shop.id).await?;
    assert_eq!(shop.failure_streak, 1);
    assert_eq!(shop.next_check_at, next_check_at);

    Ok(())
}

#[laravel::test]
async fn monitors_are_moved_into_and_out_of_a_group(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let group = create!(MonitorGroup { name: "Client Dupont" }).await?;
    let shop = create_monitor("Shop").await?;
    let blog = create_monitor("Blog").await?;

    let mut form = bulk_form("move", &[shop.id, blog.id]);
    form.push(("group_id".to_string(), group.id.to_string()));
    app.post("/monitors/bulk")
        .acting_as(&user)
        .from("/monitors")
        .form(form)
        .await
        .assert_redirect_to("/monitors");

    assert_eq!(Monitor::find_or_fail(shop.id).await?.group_id, Some(group.id));
    assert_eq!(Monitor::find_or_fail(blog.id).await?.group_id, Some(group.id));

    app.post("/monitors/bulk")
        .acting_as(&user)
        .from("/monitors")
        .form(bulk_form("move", &[shop.id]))
        .await;

    assert_eq!(Monitor::find_or_fail(shop.id).await?.group_id, None);
    assert_eq!(Monitor::find_or_fail(blog.id).await?.group_id, Some(group.id));

    Ok(())
}

#[laravel::test]
async fn selected_monitors_are_deleted(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let shop = create_monitor("Shop").await?;
    let blog = create_monitor("Blog").await?;
    let api = create_monitor("API").await?;

    app.post("/monitors/bulk")
        .acting_as(&user)
        .from("/monitors")
        .form(bulk_form("delete", &[shop.id, blog.id]))
        .await
        .assert_redirect_to("/monitors");

    let remaining = Monitor::all().await?;
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, api.id);

    Ok(())
}

#[laravel::test]
async fn invalid_bulk_requests_are_rejected(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let shop = create_monitor("Shop").await?;
    let mut unknown_group = bulk_form("move", &[shop.id]);
    unknown_group.push(("group_id".to_string(), "999".to_string()));
    let cases = [
        (bulk_form("archive", &[shop.id]), "action"),
        (bulk_form("delete", &[]), "monitor_ids"),
        (bulk_form("delete", &[shop.id, 999]), "monitor_ids.1"),
        (unknown_group, "group_id"),
    ];

    for (form, field) in cases {
        app.post("/monitors/bulk")
            .acting_as(&user)
            .from("/monitors")
            .form(form)
            .await
            .assert_redirect_back_with_errors(&[field]);
    }

    assert_eq!(Monitor::all().await?.len(), 1);

    Ok(())
}
