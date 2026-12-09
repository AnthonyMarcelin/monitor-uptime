use std::collections::HashMap;

use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::http::handlers::monitors;
use crate::models::{Check, Incident, Monitor, MonitorGroup, MonitorKind, MonitorStatus};

const DAY: i64 = 86_400;
const RECENT_CHECKS: u64 = 20;
const RECENT_INCIDENTS: u64 = 10;
const INCIDENT_LIMIT: u64 = 50;

#[derive(Serialize)]
pub struct ApiUptime {
    #[serde(rename = "24h")]
    day: Option<f64>,
    #[serde(rename = "7d")]
    week: Option<f64>,
    #[serde(rename = "30d")]
    month: Option<f64>,
}

#[derive(Serialize)]
pub struct ApiMonitor {
    id: u64,
    name: String,
    kind: MonitorKind,
    target: String,
    group: Option<String>,
    paused: bool,
    status: Option<MonitorStatus>,
    status_changed_at: Option<Timestamp>,
    last_checked_at: Option<Timestamp>,
    uptime: ApiUptime,
    link: String,
}

#[derive(Serialize)]
pub struct ApiIncident {
    id: u64,
    monitor_id: u64,
    started_at: Timestamp,
    resolved_at: Option<Timestamp>,
    duration_seconds: i64,
    cause: Option<String>,
}

#[derive(Serialize)]
pub struct ApiCheck {
    checked_at: Timestamp,
    up: bool,
    status_code: Option<i16>,
    latency_ms: Option<i32>,
    error: Option<String>,
}

#[derive(Serialize)]
pub struct ApiMonitorDetail {
    #[serde(flatten)]
    monitor: ApiMonitor,
    repository: Option<String>,
    agent_notes: Option<String>,
    open_incident: Option<ApiIncident>,
    incidents: Vec<ApiIncident>,
    checks: Vec<ApiCheck>,
}

#[laravel::query]
pub struct IncidentFilters {
    #[default]
    pub open: bool,
}

impl From<Incident> for ApiIncident {
    fn from(incident: Incident) -> Self {
        let end = incident.resolved_at.unwrap_or_else(Timestamp::now);

        Self {
            id: incident.id,
            monitor_id: incident.monitor_id,
            started_at: incident.started_at,
            resolved_at: incident.resolved_at,
            duration_seconds: end.as_second() - incident.started_at.as_second(),
            cause: incident.cause,
        }
    }
}

impl From<Check> for ApiCheck {
    fn from(check: Check) -> Self {
        Self {
            checked_at: check.checked_at,
            up: check.up,
            status_code: check.status_code,
            latency_ms: check.latency_ms,
            error: check.error,
        }
    }
}

pub async fn monitors() -> laravel::Result<Json<Vec<ApiMonitor>>> {
    Ok(Json(monitor_list().await?))
}

pub async fn monitor(monitor: Monitor) -> laravel::Result<Json<ApiMonitorDetail>> {
    Ok(Json(monitor_detail(&monitor).await?))
}

pub async fn incidents(Query(filters): Query<IncidentFilters>) -> laravel::Result<Json<Vec<ApiIncident>>> {
    Ok(Json(incident_list(filters.open).await?))
}

pub async fn monitor_list() -> laravel::Result<Vec<ApiMonitor>> {
    let groups: HashMap<u64, String> = MonitorGroup::all()
        .await?
        .into_iter()
        .map(|group| (group.id, group.name))
        .collect();
    let mut result = Vec::new();

    for monitor in Monitor::query().order_by(Monitor::name).get().await? {
        let group = monitor.group_id.and_then(|id| groups.get(&id).cloned());
        result.push(api_monitor(&monitor, group).await?);
    }

    Ok(result)
}

pub async fn monitor_detail(monitor: &Monitor) -> laravel::Result<ApiMonitorDetail> {
    let group = match monitor.group_id {
        Some(id) => MonitorGroup::find(id).await?.map(|group| group.name),
        None => None,
    };
    let incidents: Vec<ApiIncident> = Incident::query()
        .filter(Incident::monitor_id.eq(monitor.id))
        .order_by(Incident::started_at.desc())
        .limit(RECENT_INCIDENTS)
        .get()
        .await?
        .into_iter()
        .map(ApiIncident::from)
        .collect();
    let open_incident = Incident::query()
        .filter(Incident::monitor_id.eq(monitor.id) & Incident::resolved_at.is_null())
        .first()
        .await?
        .map(ApiIncident::from);
    let checks = Check::query()
        .filter(Check::monitor_id.eq(monitor.id))
        .order_by(Check::checked_at.desc())
        .limit(RECENT_CHECKS)
        .get()
        .await?
        .into_iter()
        .map(ApiCheck::from)
        .collect();

    Ok(ApiMonitorDetail {
        monitor: api_monitor(monitor, group).await?,
        repository: monitor.repository.clone(),
        agent_notes: monitor.agent_notes.clone(),
        open_incident,
        incidents,
        checks,
    })
}

pub async fn incident_list(open: bool) -> laravel::Result<Vec<ApiIncident>> {
    let mut query = Incident::query();

    if open {
        query = query.filter(Incident::resolved_at.is_null());
    }

    let incidents = query
        .order_by(Incident::started_at.desc())
        .limit(INCIDENT_LIMIT)
        .get()
        .await?
        .into_iter()
        .map(ApiIncident::from)
        .collect();

    Ok(incidents)
}

async fn api_monitor(monitor: &Monitor, group: Option<String>) -> laravel::Result<ApiMonitor> {
    let now = Timestamp::now();
    let last_check = Check::query()
        .filter(Check::monitor_id.eq(monitor.id))
        .order_by(Check::checked_at.desc())
        .first()
        .await?;
    let percent = async |days: i64| -> laravel::Result<Option<f64>> {
        Ok(monitor.uptime(now - (days * DAY).seconds(), now).await?.percent)
    };

    Ok(ApiMonitor {
        id: monitor.id,
        name: monitor.name.clone(),
        kind: monitor.kind,
        target: monitor.target(),
        group,
        paused: monitor.paused,
        status: monitor.status,
        status_changed_at: monitor.status_changed_at,
        last_checked_at: last_check.map(|check| check.checked_at),
        uptime: ApiUptime {
            day: percent(1).await?,
            week: percent(7).await?,
            month: percent(30).await?,
        },
        link: route!(monitors::show, monitor.id)?,
    })
}
