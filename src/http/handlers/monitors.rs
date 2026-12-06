use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::Monitor;
use crate::monitor_rows::{ListFilters, Window, monitor_rows};

#[laravel::input(fills = Monitor)]
#[validate(authenticated)]
pub struct MonitorForm {
    #[validate(required, max_length(255))]
    name: String,

    #[validate(required, url, max_length(2048), label = "URL")]
    url: String,

    #[validate(required, min_value(30), max_value(86400), label = "check interval")]
    interval_seconds: i32,

    #[validate(required, min_value(1), max_value(60), lte(interval_seconds), label = "timeout")]
    timeout_seconds: i32,

    #[validate(required, min_value(100), max_value(599), label = "minimum status code")]
    status_code_min: i16,

    #[validate(
        required,
        min_value(100),
        max_value(599),
        gte(status_code_min),
        label = "maximum status code"
    )]
    status_code_max: i16,

    #[serde(default)]
    follow_redirects: bool,

    #[validate(required, min_value(1), max_value(5), label = "down confirmations")]
    down_confirmations: i16,

    #[validate(max_length(255), label = "required keyword")]
    required_keyword: Option<String>,

    #[validate(max_length(255), label = "forbidden keyword")]
    forbidden_keyword: Option<String>,

    #[validate(min_value(1), max_value(10485760), label = "minimum body size")]
    min_body_bytes: Option<i32>,
}

#[laravel::auth::page(home)]
pub async fn index(Query(filters): Query<ListFilters>) -> laravel::Result<Page> {
    let now = Timestamp::now();
    let window = Window::new(filters.period, filters.from, filters.to, now)?;
    let monitors = monitor_rows(&window, now).await?;

    Ok(inertia::render("monitors/Index", props! { monitors, filters }))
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
