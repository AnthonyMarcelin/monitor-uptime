use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::str;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;
use serde::{Deserialize, Serialize};

use crate::http::handlers::heartbeats;
use crate::http::toast::Toast;
use crate::maintenance::maintenance_ends;
use crate::models::{AlertContact, Check, DnsRecordType, Incident, Monitor, MonitorGroup, MonitorKind};
use crate::monitor_detail::{DetailFilters, latency, uptimes};
use crate::monitor_rows::{ListFilters, Window, latest_incidents, monitor_rows, overview};
use crate::monitor_state::heartbeat_deadline;
use crate::services::{Checker, contains_ignoring_case};

#[laravel::input(fills = Monitor)]
#[validate(authenticated)]
pub struct MonitorForm {
    #[validate(required, max_length(255))]
    name: String,

    #[validate(exists(MonitorGroup::id), label = "group")]
    group_id: Option<u64>,

    #[validate(required, label = "type")]
    kind: MonitorKind,

    #[fill(skip)]
    #[validate(required_if(kind, "http"), url, max_length(2048), label = "URL")]
    url: Option<String>,

    #[fill(skip)]
    #[allow(clippy::duplicated_attributes)]
    #[validate(
        required_if(kind, "port"),
        required_if(kind, "ping"),
        required_if(kind, "dns"),
        max_length(255),
        regex(r"\A[^\s/:]+\z"),
        label = "host"
    )]
    host: Option<String>,

    #[fill(skip)]
    #[validate(required_if(kind, "port"), min_value(1), max_value(65535), label = "port")]
    port: Option<i32>,

    #[fill(skip)]
    #[validate(required_if(kind, "dns"), label = "record type")]
    dns_record_type: Option<DnsRecordType>,

    #[fill(skip)]
    #[validate(max_length(2000), label = "expected values")]
    dns_expected: Option<String>,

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

    #[serde(default = "default_grace_seconds")]
    #[validate(min_value(0), max_value(86400), label = "grace period")]
    grace_seconds: i32,

    #[validate(required, min_value(1), max_value(5), label = "down confirmations")]
    down_confirmations: i16,

    #[validate(max_length(255), label = "required keyword")]
    required_keyword: Option<String>,

    #[validate(max_length(255), label = "forbidden keyword")]
    forbidden_keyword: Option<String>,

    #[validate(min_value(1), max_value(10485760), label = "minimum body size")]
    min_body_bytes: Option<i32>,

    #[serde(default)]
    check_ssl: bool,

    #[serde(default)]
    check_domain: bool,

    #[validate(max_length(255), regex(r"\A[\w.-]+(/[\w.-]+)+\z"), label = "repository")]
    repository: Option<String>,

    #[validate(max_length(5000), label = "agent notes")]
    agent_notes: Option<String>,

    #[fill(skip)]
    #[serde(default)]
    #[validate(each(exists(AlertContact::id)), label = "alert contacts")]
    alert_contact_ids: Vec<u64>,
}

fn default_grace_seconds() -> i32 {
    300
}

impl MonitorForm {
    fn monitor_url(&self) -> Option<String> {
        match self.kind {
            MonitorKind::Http => self.url.clone(),
            MonitorKind::Heartbeat | MonitorKind::Port | MonitorKind::Ping | MonitorKind::Dns => None,
        }
    }

    fn monitor_address(&self) -> (Option<String>, Option<i32>) {
        match self.kind {
            MonitorKind::Port => (self.clean_host(), self.port),
            MonitorKind::Ping | MonitorKind::Dns => (self.clean_host(), None),
            MonitorKind::Http | MonitorKind::Heartbeat => (None, None),
        }
    }

    fn clean_host(&self) -> Option<String> {
        self.host.as_deref().map(|host| host.trim().to_lowercase())
    }

    fn monitor_dns(&self) -> (Option<DnsRecordType>, Option<String>) {
        match self.kind {
            MonitorKind::Dns => {
                let expected = self
                    .dns_expected
                    .as_deref()
                    .unwrap_or_default()
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .collect::<Vec<_>>()
                    .join("\n");

                (
                    self.dns_record_type,
                    Some(expected).filter(|expected| !expected.is_empty()),
                )
            }
            MonitorKind::Http | MonitorKind::Heartbeat | MonitorKind::Port | MonitorKind::Ping => (None, None),
        }
    }

    fn first_check_at(&self, now: Timestamp) -> Option<Timestamp> {
        match self.kind {
            MonitorKind::Http | MonitorKind::Port | MonitorKind::Ping | MonitorKind::Dns => None,
            MonitorKind::Heartbeat => Some(heartbeat_deadline(self.interval_seconds, self.grace_seconds, now)),
        }
    }

    fn new_token(&self, current: Option<String>) -> Option<String> {
        match self.kind {
            MonitorKind::Http | MonitorKind::Port | MonitorKind::Ping | MonitorKind::Dns => current,
            MonitorKind::Heartbeat => current.or_else(|| Some(str::random(32))),
        }
    }
}

#[laravel::auth::page(home)]
pub async fn index(Query(filters): Query<ListFilters>) -> laravel::Result<Page> {
    let now = Timestamp::now();
    let window = Window::new(filters.period, filters.from, filters.to, now)?;
    let monitors = monitor_rows(&window, now).await?;
    let overview = overview(&monitors);
    let latest_incidents = latest_incidents(8).await?;
    let groups = all_groups().await?;

    Ok(inertia::render(
        "monitors/Index",
        props! { monitors, overview, latest_incidents, groups, filters },
    ))
}

pub async fn show(monitor: Monitor, Query(filters): Query<DetailFilters>) -> laravel::Result<Page> {
    let now = Timestamp::now();
    let heartbeat_url = match (monitor.kind, &monitor.heartbeat_token) {
        (MonitorKind::Heartbeat, Some(token)) => Some(route!(heartbeats::ping, token.as_str())?),
        _ => None,
    };
    let maintenance_until = maintenance_ends(now).await?.get(&monitor.id).copied();
    let monitor_id = monitor.id;
    let interval_seconds = i64::from(monitor.interval_seconds);
    let uptime_monitor = monitor.clone();

    Ok(inertia::render(
        "monitors/Show",
        props! {
            monitor,
            heartbeat_url,
            maintenance_until,
            last_check => inertia::lazy(async move || {
                Check::query()
                    .filter(Check::monitor_id.eq(monitor_id))
                    .order_by(Check::checked_at.desc())
                    .first()
                    .await
            }),
            uptimes => inertia::lazy(async move || uptimes(&uptime_monitor, now).await),
            incidents => inertia::lazy(async move || {
                Incident::query()
                    .filter(Incident::monitor_id.eq(monitor_id))
                    .order_by(Incident::started_at.desc())
                    .limit(20)
                    .get()
                    .await
            }),
            latency => inertia::lazy(async move || latency(monitor_id, interval_seconds, filters.latency, now).await),
        },
    ))
}

async fn all_contacts() -> laravel::Result<Vec<AlertContact>> {
    AlertContact::query().order_by(AlertContact::name).get().await
}

async fn all_groups() -> laravel::Result<Vec<MonitorGroup>> {
    MonitorGroup::query().order_by(MonitorGroup::name).get().await
}

pub async fn create() -> laravel::Result<Page> {
    let contacts = all_contacts().await?;
    let groups = all_groups().await?;

    Ok(inertia::render("monitors/Create", props! { contacts, groups }))
}

pub async fn store(checker: Inject<Checker>, Valid(form): Valid<MonitorForm>) -> laravel::Result<Redirect> {
    reject_keyword_problems(keyword_problems(&form, None, &checker).await)?;
    create_monitor(&form).await?;

    Ok(redirect!(index))
}

pub async fn create_monitor(form: &MonitorForm) -> laravel::Result<Monitor> {
    let (host, port) = form.monitor_address();
    let (dns_record_type, dns_expected) = form.monitor_dns();
    let monitor = create!(Monitor {
        url: form.monitor_url(),
        host: host,
        port: port,
        dns_record_type: dns_record_type,
        dns_expected: dns_expected,
        heartbeat_token: form.new_token(None),
        next_check_at: form.first_check_at(Timestamp::now()),
        ..form
    })
    .await?;
    monitor.alert_contacts().sync(&form.alert_contact_ids).await?;

    Ok(monitor)
}

pub async fn edit(monitor: Monitor) -> laravel::Result<Page> {
    let contacts = all_contacts().await?;
    let groups = all_groups().await?;
    let alert_contact_ids: Vec<u64> = monitor
        .alert_contacts()
        .get()
        .await?
        .into_iter()
        .map(|contact| contact.id)
        .collect();

    Ok(inertia::render(
        "monitors/Edit",
        props! { monitor, contacts, groups, alert_contact_ids },
    ))
}

pub async fn update(
    mut monitor: Monitor,
    checker: Inject<Checker>,
    Valid(form): Valid<MonitorForm>,
) -> laravel::Result<Redirect> {
    reject_keyword_problems(keyword_problems(&form, Some(&monitor), &checker).await)?;
    update_monitor(&mut monitor, &form).await?;

    Ok(redirect!(index))
}

/// Checks the keywords against the page as it is now, so a keyword that checks would never find
/// is refused on save instead of reporting the monitor down. Only runs when the URL or a keyword
/// changed, and lets the save through when the page cannot be loaded or answers with an
/// unaccepted status.
pub async fn keyword_problems(
    form: &MonitorForm,
    current: Option<&Monitor>,
    checker: &Checker,
) -> Vec<(&'static str, String)> {
    let required = form
        .required_keyword
        .as_deref()
        .map(str::trim)
        .filter(|keyword| !keyword.is_empty());
    let forbidden = form
        .forbidden_keyword
        .as_deref()
        .map(str::trim)
        .filter(|keyword| !keyword.is_empty());
    let Some(url) = form.monitor_url() else {
        return Vec::new();
    };
    if required.is_none() && forbidden.is_none() {
        return Vec::new();
    }
    let unchanged = current.is_some_and(|monitor| {
        monitor.url.as_deref() == Some(url.as_str())
            && monitor.follow_redirects == form.follow_redirects
            && monitor.required_keyword.as_deref() == required
            && monitor.forbidden_keyword.as_deref() == forbidden
    });
    if unchanged {
        return Vec::new();
    }

    let timeout_seconds = form.timeout_seconds.clamp(1, 10);
    let Some((status, body)) = checker.fetch(&url, form.follow_redirects, timeout_seconds).await else {
        return Vec::new();
    };
    if !(form.status_code_min..=form.status_code_max).contains(&status) {
        return Vec::new();
    }

    let mut problems = Vec::new();
    if let Some(keyword) = required
        && !contains_ignoring_case(&body, keyword)
    {
        problems.push((
            "required_keyword",
            format!(
                "\"{keyword}\" is not in the page this URL returns right now, so the monitor would be down. \
                 If the site builds its text with JavaScript, checks do not see it: pick a word from the page source (view-source:)."
            ),
        ));
    }
    if let Some(keyword) = forbidden
        && contains_ignoring_case(&body, keyword)
    {
        problems.push((
            "forbidden_keyword",
            format!("\"{keyword}\" is already on the page this URL returns, so the monitor would be down."),
        ));
    }

    problems
}

fn reject_keyword_problems(problems: Vec<(&'static str, String)>) -> laravel::Result<()> {
    if problems.is_empty() {
        return Ok(());
    }
    let mut errors = InvalidInput::new();
    for (field, message) in problems {
        errors.add(field, message);
    }

    Err(errors.into())
}

pub async fn update_monitor(monitor: &mut Monitor, form: &MonitorForm) -> laravel::Result<()> {
    let url = form.monitor_url();
    let ssl_target_changed = monitor.url != url || monitor.check_ssl != form.check_ssl;
    let domain_target_changed = monitor.url != url || monitor.check_domain != form.check_domain;
    let timing_changed = monitor.kind != form.kind
        || (form.kind == MonitorKind::Heartbeat
            && (monitor.interval_seconds != form.interval_seconds || monitor.grace_seconds != form.grace_seconds));
    let next_check_at = if timing_changed {
        form.first_check_at(Timestamp::now())
    } else {
        monitor.next_check_at
    };
    let heartbeat_token = form.new_token(monitor.heartbeat_token.clone());

    let (host, port) = form.monitor_address();
    let (dns_record_type, dns_expected) = form.monitor_dns();

    update!(monitor {
        url: url,
        host: host,
        port: port,
        dns_record_type: dns_record_type,
        dns_expected: dns_expected,
        heartbeat_token: heartbeat_token,
        next_check_at: next_check_at,
        ..form
    })
    .await?;

    if ssl_target_changed {
        update!(monitor {
            ssl_expires_at: None,
            ssl_error: None,
            ssl_checked_at: None,
            ssl_reminded_days: None,
        })
        .await?;
    }

    if domain_target_changed {
        update!(monitor {
            domain_expires_at: None,
            domain_error: None,
            domain_checked_at: None,
            domain_reminded_days: None,
        })
        .await?;
    }

    monitor.alert_contacts().sync(&form.alert_contact_ids).await?;

    Ok(())
}

pub async fn destroy(monitor: Monitor) -> laravel::Result<Redirect> {
    monitor.delete().await?;

    Ok(redirect!(index))
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BulkAction {
    Pause,
    Resume,
    Move,
    Delete,
}

#[laravel::input]
#[validate(authenticated)]
pub struct BulkForm {
    #[validate(required)]
    action: BulkAction,

    #[validate(required, each(exists(Monitor::id)), label = "monitors")]
    monitor_ids: Vec<u64>,

    #[validate(exists(MonitorGroup::id), label = "group")]
    group_id: Option<u64>,
}

pub async fn bulk(Valid(form): Valid<BulkForm>) -> laravel::Result<Redirect> {
    let ids = &form.monitor_ids;
    let selected = || Monitor::query().filter(Monitor::id.is_in(ids));

    let done = match form.action {
        BulkAction::Pause => {
            update!(selected() { paused: true }).await?;
            "paused"
        }
        BulkAction::Resume => {
            resume(ids, Timestamp::now()).await?;
            "resumed"
        }
        BulkAction::Move => {
            update!(selected() { group_id: form.group_id }).await?;
            "moved"
        }
        BulkAction::Delete => {
            selected().delete().await?;
            "deleted"
        }
    };

    let count = ids.len();
    let noun = if count == 1 { "monitor" } else { "monitors" };
    inertia::flash(
        "toast",
        Toast {
            kind: "success",
            message: format!("{count} {noun} {done}."),
        },
    )?;

    Ok(Redirect::back())
}

pub async fn resume(ids: &[u64], now: Timestamp) -> laravel::Result<()> {
    update!(
        Monitor::query().filter(Monitor::id.is_in(ids) & Monitor::kind.ne(MonitorKind::Heartbeat) & Monitor::paused.eq(true)) {
            paused: false,
            failure_streak: 0,
            next_check_at: None,
        }
    )
    .await?;

    let heartbeats = Monitor::query()
        .filter(Monitor::id.is_in(ids) & Monitor::kind.eq(MonitorKind::Heartbeat) & Monitor::paused.eq(true))
        .get()
        .await?;

    for mut heartbeat in heartbeats {
        let deadline = heartbeat_deadline(heartbeat.interval_seconds, heartbeat.grace_seconds, now);
        update!(heartbeat {
            paused: false,
            failure_streak: 0,
            next_check_at: Some(deadline),
        })
        .await?;
    }

    Ok(())
}
