use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;

use crate::models::Monitor;

#[laravel::input(fills = Monitor)]
#[validate(authenticated)]
pub struct MonitorForm {
    #[validate(required, max_length(255))]
    name: String,

    #[validate(required, url, max_length(2048))]
    url: String,

    #[validate(required, min_value(30), max_value(86400))]
    interval_seconds: i32,

    #[validate(required, min_value(1), max_value(60), lte(interval_seconds))]
    timeout_seconds: i32,

    #[validate(required, min_value(100), max_value(599))]
    status_code_min: i16,

    #[validate(required, min_value(100), max_value(599), gte(status_code_min))]
    status_code_max: i16,

    #[serde(default)]
    follow_redirects: bool,
}

#[laravel::auth::page(home)]
pub async fn index() -> laravel::Result<Page> {
    let monitors = Monitor::query().order_by(Monitor::name).get().await?;

    Ok(inertia::render("monitors/Index", props! { monitors }))
}

pub async fn create() -> Page {
    inertia::render("monitors/Create", props! {})
}

pub async fn store(Valid(form): Valid<MonitorForm>) -> laravel::Result<Redirect> {
    create!(Monitor { ..form }).await?;

    Ok(redirect!(index))
}

pub async fn edit(monitor: Monitor) -> Page {
    inertia::render("monitors/Edit", props! { monitor })
}

pub async fn update(mut monitor: Monitor, Valid(form): Valid<MonitorForm>) -> laravel::Result<Redirect> {
    update!(monitor { ..form }).await?;

    Ok(redirect!(index))
}

pub async fn destroy(monitor: Monitor) -> laravel::Result<Redirect> {
    monitor.delete().await?;

    Ok(redirect!(index))
}
