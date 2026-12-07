use app::models::{MaintenanceKind, MaintenanceWindow, Monitor, MonitorStatus, StatusPage, User};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::{date, time};
use laravel::time::tz::TimeZone;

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

async fn window_running_now(monitor: &Monitor) -> laravel::Result<MaintenanceWindow> {
    let started = Timestamp::now() - 10.minutes();
    let window = create!(MaintenanceWindow {
        name: "Updates",
        kind: MaintenanceKind::Daily,
        timezone: "UTC",
        start_time: started.to_zoned_datetime(TimeZone::UTC).time(),
        duration_minutes: 60,
    })
    .await?;
    window.monitors().sync(&[monitor.id]).await?;

    Ok(window)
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

#[laravel::test]
async fn the_index_lists_windows_with_their_state(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let shop = create_monitor("Shop").await?;
    window_running_now(&shop).await?;
    create!(MaintenanceWindow {
        name: "Backups",
        kind: MaintenanceKind::Once,
        timezone: "Europe/Paris",
        start_date: Some(date(2020, 1, 1)),
        start_time: time(3, 0, 0, 0),
        duration_minutes: 30,
    })
    .await?;

    app.get("/maintenance-windows")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("maintenance-windows/Index")
        .has_count("windows", 2)
        .equals("windows.0.name", "Backups")
        .equals("windows.0.monitors_count", 0)
        .equals("windows.0.active_until", serde_json::Value::Null)
        .equals("windows.1.name", "Updates")
        .equals("windows.1.monitors_count", 1)
        .has("windows.1.active_until");

    Ok(())
}

#[laravel::test]
async fn the_edit_page_gets_the_window_and_its_monitors(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let shop = create_monitor("Shop").await?;
    create_monitor("Blog").await?;
    let window = create!(MaintenanceWindow {
        name: "Weekend",
        kind: MaintenanceKind::Weekly,
        timezone: "Europe/Paris",
        start_time: time(2, 0, 0, 0),
        duration_minutes: 120,
        weekdays: (1 << 5) | (1 << 6),
    })
    .await?;
    window.monitors().sync(&[shop.id]).await?;

    app.get(format!("/maintenance-windows/{}/edit", window.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_inertia()
        .component("maintenance-windows/Edit")
        .equals("window.name", "Weekend")
        .equals("window.weekdays", 96)
        .has_count("monitors", 2)
        .equals("monitor_ids", serde_json::json!([shop.id]));

    Ok(())
}

#[laravel::test]
async fn monitor_pages_show_when_maintenance_ends(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let shop = create_monitor("Shop").await?;
    create_monitor("Blog").await?;
    window_running_now(&shop).await?;

    app.get("/monitors")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("monitors.0.name", "Blog")
        .equals("monitors.0.maintenance_until", serde_json::Value::Null)
        .equals("monitors.1.name", "Shop")
        .has("monitors.1.maintenance_until");

    app.get(format!("/monitors/{}", shop.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .has("maintenance_until");

    Ok(())
}

#[laravel::test]
async fn the_public_page_shows_monitors_under_maintenance(app: Application) -> laravel::Result<()> {
    let shop = create!(Monitor {
        name: "Shop",
        url: "https://shop.example.com",
        status: Some(MonitorStatus::Down),
    })
    .await?;
    let page = create!(StatusPage {
        name: "Client Dupont",
        slug: "client-dupont",
    })
    .await?;
    page.monitors().sync(&[shop.id]).await?;
    window_running_now(&shop).await?;

    app.get("/status/client-dupont")
        .await
        .assert_inertia()
        .equals("monitors.0.status", "maintenance")
        .equals("overall", "operational");

    Ok(())
}
