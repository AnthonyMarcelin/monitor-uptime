use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::{Date, Time};
use serde::Serialize;

use crate::models::{MaintenanceKind, MaintenanceWindow, Monitor};

#[laravel::input(fills = MaintenanceWindow)]
#[validate(authenticated)]
pub struct MaintenanceWindowForm {
    #[validate(required, max_length(255))]
    name: String,

    #[validate(required, label = "type")]
    kind: MaintenanceKind,

    #[validate(required, timezone, label = "time zone")]
    timezone: String,

    #[fill(skip)]
    #[validate(required_if(kind, "once"), label = "date")]
    start_date: Option<Date>,

    #[validate(required, label = "start time")]
    start_time: Time,

    #[validate(required, min_value(1), max_value(10080), label = "duration")]
    duration_minutes: i32,

    #[fill(skip)]
    #[serde(default)]
    #[validate(required_if(kind, "weekly"), each(min_value(1), max_value(7)), label = "days")]
    weekdays: Vec<i16>,

    #[fill(skip)]
    #[validate(
        required_if(kind, "monthly"),
        min_value(1),
        max_value(31),
        label = "day of the month"
    )]
    day_of_month: Option<i16>,

    #[fill(skip)]
    #[serde(default)]
    #[validate(each(exists(Monitor::id)), label = "monitors")]
    monitor_ids: Vec<u64>,
}

impl MaintenanceWindowForm {
    fn start_date(&self) -> Option<Date> {
        match self.kind {
            MaintenanceKind::Once => self.start_date,
            MaintenanceKind::Daily | MaintenanceKind::Weekly | MaintenanceKind::Monthly => None,
        }
    }

    fn weekday_mask(&self) -> i16 {
        match self.kind {
            MaintenanceKind::Weekly => self.weekdays.iter().fold(0, |mask, day| mask | 1 << (day - 1)),
            MaintenanceKind::Once | MaintenanceKind::Daily | MaintenanceKind::Monthly => 0,
        }
    }

    fn day_of_month(&self) -> Option<i16> {
        match self.kind {
            MaintenanceKind::Monthly => self.day_of_month,
            MaintenanceKind::Once | MaintenanceKind::Daily | MaintenanceKind::Weekly => None,
        }
    }
}

#[derive(Serialize)]
struct MaintenanceWindowRow {
    #[serde(flatten)]
    window: MaintenanceWindow,
    monitors_count: u64,
    active_until: Option<Timestamp>,
}

async fn all_monitors() -> laravel::Result<Vec<Monitor>> {
    Monitor::query().order_by(Monitor::name).get().await
}

pub async fn index() -> laravel::Result<Page> {
    let now = Timestamp::now();
    let windows: Vec<MaintenanceWindowRow> = MaintenanceWindow::query()
        .with_count(MaintenanceWindow::monitors)
        .order_by(MaintenanceWindow::name)
        .get()
        .await?
        .into_iter()
        .map(|window| MaintenanceWindowRow {
            monitors_count: window.monitors.count(),
            active_until: window.active_until(now),
            window,
        })
        .collect();

    Ok(inertia::render("maintenance-windows/Index", props! { windows }))
}

pub async fn create() -> laravel::Result<Page> {
    let monitors = all_monitors().await?;

    Ok(inertia::render("maintenance-windows/Create", props! { monitors }))
}

pub async fn store(Valid(form): Valid<MaintenanceWindowForm>) -> laravel::Result<Redirect> {
    let window = create!(MaintenanceWindow {
        start_date: form.start_date(),
        weekdays: form.weekday_mask(),
        day_of_month: form.day_of_month(),
        ..&form
    })
    .await?;
    window.monitors().sync(&form.monitor_ids).await?;

    Ok(redirect!(index))
}

pub async fn edit(maintenance_window: MaintenanceWindow) -> laravel::Result<Page> {
    let monitors = all_monitors().await?;
    let monitor_ids: Vec<u64> = maintenance_window
        .monitors()
        .get()
        .await?
        .into_iter()
        .map(|monitor| monitor.id)
        .collect();

    Ok(inertia::render(
        "maintenance-windows/Edit",
        props! { window => maintenance_window, monitors, monitor_ids },
    ))
}

pub async fn update(
    mut maintenance_window: MaintenanceWindow,
    Valid(form): Valid<MaintenanceWindowForm>,
) -> laravel::Result<Redirect> {
    update!(maintenance_window {
        start_date: form.start_date(),
        weekdays: form.weekday_mask(),
        day_of_month: form.day_of_month(),
        ..&form
    })
    .await?;
    maintenance_window.monitors().sync(&form.monitor_ids).await?;

    Ok(redirect!(index))
}

pub async fn destroy(maintenance_window: MaintenanceWindow) -> laravel::Result<Redirect> {
    maintenance_window.delete().await?;

    Ok(redirect!(index))
}
