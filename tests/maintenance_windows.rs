use app::models::{MaintenanceKind, MaintenanceWindow, Monitor, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil::{date, time};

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

fn form(kind: &str, extra: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut form: Vec<(String, String)> = [
        ("name", "WordPress updates"),
        ("kind", kind),
        ("timezone", "Europe/Paris"),
        ("start_date", "2026-12-24"),
        ("start_time", "02:00"),
        ("duration_minutes", "120"),
        ("weekdays[0]", "6"),
        ("weekdays[1]", "7"),
        ("day_of_month", "15"),
    ]
    .iter()
    .map(|(name, value)| (name.to_string(), value.to_string()))
    .collect();

    for (name, value) in extra {
        form.retain(|(existing, _)| existing != name);
        form.push((name.to_string(), value.to_string()));
    }

    form
}

fn without(mut form: Vec<(String, String)>, prefix: &str) -> Vec<(String, String)> {
    form.retain(|(name, _)| !name.starts_with(prefix));
    form
}

async fn only_window() -> laravel::Result<MaintenanceWindow> {
    Ok(MaintenanceWindow::all().await?.remove(0))
}

#[laravel::test]
async fn guests_cannot_manage_maintenance_windows(app: Application) -> laravel::Result<()> {
    app.get("/maintenance-windows").await.assert_redirect_to("/login");
    app.post("/maintenance-windows")
        .form(form("daily", &[]))
        .await
        .assert_redirect_to("/login");

    assert!(MaintenanceWindow::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_weekly_window_stores_its_days_as_a_mask(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let shop = create_monitor("Shop").await?;
    let mut form = form("weekly", &[]);
    form.push(("monitor_ids[0]".to_string(), shop.id.to_string()));

    app.post("/maintenance-windows")
        .acting_as(&user)
        .form(form)
        .await
        .assert_redirect_to("/maintenance-windows");

    let window = only_window().await?;
    assert_eq!(window.kind, MaintenanceKind::Weekly);
    assert_eq!(window.weekdays, (1 << 5) | (1 << 6));
    assert_eq!(window.start_time, time(2, 0, 0, 0));
    assert_eq!(window.start_date, None);
    assert_eq!(window.day_of_month, None);
    assert_eq!(window.monitors().get().await?.len(), 1);

    Ok(())
}

#[laravel::test]
async fn a_one_off_window_keeps_only_its_date(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.post("/maintenance-windows")
        .acting_as(&user)
        .form(form("once", &[]))
        .await;

    let window = only_window().await?;
    assert_eq!(window.start_date, Some(date(2026, 12, 24)));
    assert_eq!(window.weekdays, 0);
    assert_eq!(window.day_of_month, None);

    Ok(())
}

#[laravel::test]
async fn a_monthly_window_keeps_only_its_day(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.post("/maintenance-windows")
        .acting_as(&user)
        .form(form("monthly", &[]))
        .await;

    let window = only_window().await?;
    assert_eq!(window.day_of_month, Some(15));
    assert_eq!(window.start_date, None);
    assert_eq!(window.weekdays, 0);

    Ok(())
}

#[laravel::test]
async fn each_type_requires_its_own_field(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let cases = [
        (without(form("once", &[]), "start_date"), "start_date"),
        (without(form("weekly", &[]), "weekdays"), "weekdays"),
        (without(form("monthly", &[]), "day_of_month"), "day_of_month"),
    ];

    for (form, field) in cases {
        app.post("/maintenance-windows")
            .acting_as(&user)
            .from("/maintenance-windows/create")
            .form(form)
            .await
            .assert_redirect_back_with_errors(&[field]);
    }

    app.post("/maintenance-windows")
        .acting_as(&user)
        .form(without(form("daily", &[]), "weekdays"))
        .await
        .assert_redirect_to("/maintenance-windows");

    Ok(())
}

#[laravel::test]
async fn invalid_values_are_rejected(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let cases = [
        (form("daily", &[("timezone", "Mars/Olympus")]), "timezone"),
        (form("daily", &[("start_time", "25:00")]), "start_time"),
        (form("daily", &[("duration_minutes", "0")]), "duration_minutes"),
        (form("daily", &[("duration_minutes", "10081")]), "duration_minutes"),
        (form("weekly", &[("weekdays[1]", "8")]), "weekdays.1"),
        (form("monthly", &[("day_of_month", "32")]), "day_of_month"),
        (form("hourly", &[]), "kind"),
    ];

    for (form, field) in cases {
        app.post("/maintenance-windows")
            .acting_as(&user)
            .from("/maintenance-windows/create")
            .form(form)
            .await
            .assert_redirect_back_with_errors(&[field]);
    }

    assert!(MaintenanceWindow::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn a_window_is_updated_and_its_monitors_replaced(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let shop = create_monitor("Shop").await?;
    let blog = create_monitor("Blog").await?;
    let window = create!(MaintenanceWindow {
        name: "Old",
        kind: MaintenanceKind::Weekly,
        timezone: "UTC",
        start_time: time(1, 0, 0, 0),
        duration_minutes: 30,
        weekdays: 1,
    })
    .await?;
    window.monitors().sync(&[shop.id]).await?;

    let mut form = form("daily", &[("start_time", "03:30")]);
    form.push(("monitor_ids[0]".to_string(), blog.id.to_string()));
    app.put(format!("/maintenance-windows/{}", window.id))
        .acting_as(&user)
        .form(form)
        .await
        .assert_redirect_to("/maintenance-windows");

    let window = MaintenanceWindow::find_or_fail(window.id).await?;
    assert_eq!(window.kind, MaintenanceKind::Daily);
    assert_eq!(window.weekdays, 0);
    assert_eq!(window.start_time, time(3, 30, 0, 0));
    let monitors = window.monitors().get().await?;
    assert_eq!(monitors.len(), 1);
    assert_eq!(monitors[0].id, blog.id);

    Ok(())
}

#[laravel::test]
async fn deleting_a_window_keeps_its_monitors(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let shop = create_monitor("Shop").await?;
    let window = create!(MaintenanceWindow {
        name: "Old",
        kind: MaintenanceKind::Daily,
        timezone: "UTC",
        start_time: time(1, 0, 0, 0),
        duration_minutes: 30,
    })
    .await?;
    window.monitors().sync(&[shop.id]).await?;

    app.delete(format!("/maintenance-windows/{}", window.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/maintenance-windows");

    assert!(MaintenanceWindow::all().await?.is_empty());
    assert_eq!(Monitor::all().await?.len(), 1);

    Ok(())
}
