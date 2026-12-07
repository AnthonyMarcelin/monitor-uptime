use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Incident, Monitor, MonitorStatus, StatusPage};
use crate::monitor_rows::{Bar, MonitorRow, Window, rows_for};

pub const BAR_DAYS: i64 = 90;
pub const INCIDENT_DAYS: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PublicStatus {
    Up,
    Down,
    Paused,
    Pending,
    Maintenance,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Overall {
    Operational,
    PartialOutage,
    MajorOutage,
}

#[derive(Serialize)]
pub struct PublicMonitor {
    pub name: String,
    pub status: PublicStatus,
    pub uptime: Option<f64>,
    pub bars: Vec<Bar>,
}

#[derive(Serialize)]
pub struct PublicIncident {
    pub id: u64,
    pub monitor: String,
    pub started_at: Timestamp,
    pub resolved_at: Option<Timestamp>,
}

impl From<MonitorRow> for PublicMonitor {
    fn from(row: MonitorRow) -> Self {
        let status = match (row.monitor.paused, row.maintenance_until, row.monitor.status) {
            (true, _, _) => PublicStatus::Paused,
            (false, Some(_), _) => PublicStatus::Maintenance,
            (false, None, Some(MonitorStatus::Up)) => PublicStatus::Up,
            (false, None, Some(MonitorStatus::Down)) => PublicStatus::Down,
            (false, None, None) => PublicStatus::Pending,
        };

        Self {
            name: row.monitor.name,
            status,
            uptime: row.uptime,
            bars: row.bars,
        }
    }
}

pub fn overall(statuses: &[PublicStatus]) -> Overall {
    let checked = statuses
        .iter()
        .filter(|status| matches!(status, PublicStatus::Up | PublicStatus::Down))
        .count();
    let down = statuses.iter().filter(|status| **status == PublicStatus::Down).count();

    match down {
        0 => Overall::Operational,
        down if down == checked => Overall::MajorOutage,
        _ => Overall::PartialOutage,
    }
}

pub async fn public_monitors(page: &StatusPage, now: Timestamp) -> laravel::Result<Vec<PublicMonitor>> {
    let monitors = page.monitors().query().order_by(Monitor::name).get().await?;
    let window = Window::daily(BAR_DAYS, now)?;

    Ok(rows_for(monitors, &window, now)
        .await?
        .into_iter()
        .map(PublicMonitor::from)
        .collect())
}

pub async fn public_incidents(page: &StatusPage, now: Timestamp) -> laravel::Result<Vec<PublicIncident>> {
    let monitor_ids: Vec<u64> = page
        .monitors()
        .get()
        .await?
        .into_iter()
        .map(|monitor| monitor.id)
        .collect();
    let since = now - (INCIDENT_DAYS * 24).hours();

    Ok(Incident::query()
        .with(Incident::monitor)
        .filter(
            Incident::monitor_id.is_in(&monitor_ids)
                & (Incident::resolved_at.is_null() | Incident::resolved_at.gt(since)),
        )
        .order_by(Incident::started_at.desc())
        .get()
        .await?
        .into_iter()
        .map(|incident| PublicIncident {
            id: incident.id,
            monitor: incident.monitor.name.clone(),
            started_at: incident.started_at,
            resolved_at: incident.resolved_at,
        })
        .collect())
}
