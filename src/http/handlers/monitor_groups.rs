use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest};
use serde::Serialize;

use crate::models::MonitorGroup;

#[laravel::input(fills = MonitorGroup)]
pub struct MonitorGroupForm {
    #[validate(required, max_length(255))]
    name: String,
}

impl ValidatesRequest for MonitorGroupForm {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, request: &Request, rules: Rules) -> laravel::Result<Rules> {
        let unique = match request.route("monitor_group").and_then(|id| id.parse::<u64>().ok()) {
            Some(id) => Rule::unique(MonitorGroup::name).ignore(id),
            None => Rule::unique(MonitorGroup::name),
        };

        Ok(rules.field("name", [unique]))
    }
}

#[derive(Serialize)]
struct MonitorGroupRow {
    #[serde(flatten)]
    group: MonitorGroup,
    monitors_count: u64,
}

pub async fn index() -> laravel::Result<Page> {
    let groups: Vec<MonitorGroupRow> = MonitorGroup::query()
        .with_count(MonitorGroup::monitors)
        .order_by(MonitorGroup::name)
        .get()
        .await?
        .into_iter()
        .map(|group| MonitorGroupRow {
            monitors_count: group.monitors.count(),
            group,
        })
        .collect();

    Ok(inertia::render("monitor-groups/Index", props! { groups }))
}

pub async fn store(Valid(form): Valid<MonitorGroupForm>) -> laravel::Result<Redirect> {
    create!(MonitorGroup { ..&form }).await?;

    Ok(redirect!(index))
}

pub async fn update(
    mut monitor_group: MonitorGroup,
    Valid(form): Valid<MonitorGroupForm>,
) -> laravel::Result<Redirect> {
    update!(monitor_group { ..&form }).await?;

    Ok(redirect!(index))
}

pub async fn destroy(monitor_group: MonitorGroup) -> laravel::Result<Redirect> {
    monitor_group.delete().await?;

    Ok(redirect!(index))
}
