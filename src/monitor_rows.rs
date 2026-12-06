use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Check, Incident, Monitor};
use crate::uptime::uptime_between;

const HOUR: i64 = 3600;
const BAR_COUNT: i64 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BarStatus {
    Up,
    Down,
    NoData,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bar {
    pub starts_at: Timestamp,
    pub status: BarStatus,
    pub latency_ms: Option<i32>,
}

#[derive(Serialize)]
pub struct MonitorRow {
    #[serde(flatten)]
    pub monitor: Monitor,
    pub uptime_24h: Option<f64>,
    pub bars: Vec<Bar>,
}

#[derive(db::FromRow)]
struct FirstCheck {
    monitor_id: u64,
    first_checked_at: Timestamp,
}

pub async fn monitor_rows(now: Timestamp) -> laravel::Result<Vec<MonitorRow>> {
    let day_ago = now - (BAR_COUNT * HOUR).seconds();
    let bars_start = start_of_hour(now)? - ((BAR_COUNT - 1) * HOUR).seconds();
    let window_start = day_ago.min(bars_start);

    let monitors = Monitor::query().order_by(Monitor::name).get().await?;

    let mut checks_by_monitor: HashMap<u64, Vec<Check>> = HashMap::new();
    for check in Check::query().filter(Check::checked_at.ge(window_start)).get().await? {
        checks_by_monitor.entry(check.monitor_id).or_default().push(check);
    }

    let mut incidents_by_monitor: HashMap<u64, Vec<Incident>> = HashMap::new();
    for incident in Incident::query()
        .filter(Incident::resolved_at.is_null() | Incident::resolved_at.gt(window_start))
        .get()
        .await?
    {
        incidents_by_monitor
            .entry(incident.monitor_id)
            .or_default()
            .push(incident);
    }

    let first_checks: Vec<FirstCheck> = db::table("checks")
        .select(("monitor_id", col("checked_at").min().alias("first_checked_at")))
        .group_by(["monitor_id"])
        .get()
        .await?;
    let first_check_by_monitor: HashMap<u64, Timestamp> = first_checks
        .into_iter()
        .map(|first| (first.monitor_id, first.first_checked_at))
        .collect();

    Ok(monitors
        .into_iter()
        .map(|monitor| {
            let checks = checks_by_monitor.remove(&monitor.id).unwrap_or_default();
            let incidents = incidents_by_monitor.remove(&monitor.id).unwrap_or_default();
            let first_check_at = first_check_by_monitor.get(&monitor.id).copied();

            MonitorRow {
                uptime_24h: uptime_between(&incidents, first_check_at, day_ago, now, now).percent,
                bars: bars(bars_start, &checks, &incidents, now),
                monitor,
            }
        })
        .collect())
}

pub fn bars(start: Timestamp, checks: &[Check], incidents: &[Incident], now: Timestamp) -> Vec<Bar> {
    (0..BAR_COUNT)
        .map(|index| {
            let starts_at = start + (index * HOUR).seconds();
            let ends_at = starts_at + HOUR.seconds();

            let in_bar: Vec<&Check> = checks
                .iter()
                .filter(|check| check.checked_at >= starts_at && check.checked_at < ends_at)
                .collect();

            let down = incidents
                .iter()
                .any(|incident| incident.started_at < ends_at && incident.resolved_at.unwrap_or(now) > starts_at);

            let status = if down {
                BarStatus::Down
            } else if in_bar.is_empty() {
                BarStatus::NoData
            } else {
                BarStatus::Up
            };

            let latencies: Vec<i64> = in_bar
                .iter()
                .filter_map(|check| check.latency_ms)
                .map(i64::from)
                .collect();
            let latency_ms = if latencies.is_empty() {
                None
            } else {
                i32::try_from(latencies.iter().sum::<i64>() / latencies.len() as i64).ok()
            };

            Bar {
                starts_at,
                status,
                latency_ms,
            }
        })
        .collect()
}

fn start_of_hour(timestamp: Timestamp) -> laravel::Result<Timestamp> {
    let second = timestamp.as_second();

    Ok(Timestamp::from_second(second - second.rem_euclid(HOUR))?)
}
