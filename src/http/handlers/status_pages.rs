use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde::Serialize;

use crate::models::{Monitor, StatusPage};
use crate::public_status::{overall, public_incidents, public_monitors};

#[laravel::input(fills = StatusPage)]
pub struct StatusPageForm {
    #[validate(required, max_length(255))]
    name: String,

    #[validate(required, max_length(100), regex(r"\A[a-z0-9]+(-[a-z0-9]+)*\z"), label = "address")]
    slug: String,

    #[validate(max_length(1000))]
    description: Option<String>,

    #[serde(default)]
    published: bool,

    #[fill(skip)]
    #[serde(default)]
    #[validate(each(exists(Monitor::id)), label = "monitors")]
    monitor_ids: Vec<u64>,
}

impl ValidatesRequest for StatusPageForm {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let unique = match request.route("status_page").and_then(|id| id.parse::<u64>().ok()) {
            Some(id) => Rule::unique(StatusPage::slug).ignore(id),
            None => Rule::unique(StatusPage::slug),
        };

        Ok(rules.field("slug", [unique]))
    }
}

#[derive(Serialize)]
struct StatusPageRow {
    #[serde(flatten)]
    page: StatusPage,
    monitors_count: u64,
}

async fn all_monitors() -> laravel::Result<Vec<Monitor>> {
    Monitor::query().order_by(Monitor::name).get().await
}

pub async fn index() -> laravel::Result<Page> {
    let pages: Vec<StatusPageRow> = StatusPage::query()
        .with_count(StatusPage::monitors)
        .order_by(StatusPage::name)
        .get()
        .await?
        .into_iter()
        .map(|page| StatusPageRow {
            monitors_count: page.monitors.count(),
            page,
        })
        .collect();

    Ok(inertia::render("status-pages/Index", props! { pages }))
}

pub async fn create() -> laravel::Result<Page> {
    let monitors = all_monitors().await?;

    Ok(inertia::render("status-pages/Create", props! { monitors }))
}

pub async fn store(Valid(form): Valid<StatusPageForm>) -> laravel::Result<Redirect> {
    let page = create!(StatusPage { ..&form }).await?;
    page.monitors().sync(&form.monitor_ids).await?;

    Ok(redirect!(index))
}

pub async fn edit(status_page: StatusPage) -> laravel::Result<Page> {
    let monitors = all_monitors().await?;
    let monitor_ids: Vec<u64> = status_page
        .monitors()
        .get()
        .await?
        .into_iter()
        .map(|monitor| monitor.id)
        .collect();

    Ok(inertia::render(
        "status-pages/Edit",
        props! { page => status_page, monitors, monitor_ids },
    ))
}

pub async fn update(mut status_page: StatusPage, Valid(form): Valid<StatusPageForm>) -> laravel::Result<Redirect> {
    update!(status_page { ..&form }).await?;
    status_page.monitors().sync(&form.monitor_ids).await?;

    Ok(redirect!(index))
}

pub async fn destroy(status_page: StatusPage) -> laravel::Result<Redirect> {
    status_page.delete().await?;

    Ok(redirect!(index))
}

pub async fn public(status_page: StatusPage) -> laravel::Result<Page> {
    if !status_page.published {
        laravel::abort!(404);
    }

    let now = Timestamp::now();
    let monitors = public_monitors(&status_page, now).await?;
    let incidents = public_incidents(&status_page, now).await?;
    let statuses: Vec<_> = monitors.iter().map(|monitor| monitor.status).collect();

    Ok(inertia::render(
        "status-pages/Public",
        props! {
            page => props! {
                name => status_page.name,
                description => status_page.description,
            },
            overall => overall(&statuses),
            monitors,
            incidents,
        },
    ))
}
