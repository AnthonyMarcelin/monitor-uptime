use std::collections::HashMap;

use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::time::tz::TimeZone;
use serde::{Deserialize, Serialize};

use crate::maintenance::maintenance_ends;
use crate::models::{Incident, Monitor};
use crate::uptime::{Uptime, uptime_between};

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;
const MAX_BARS: i64 = 31;
const BAR_SIZES: [i64; 6] = [HOUR, 6 * HOUR, DAY, 7 * DAY, 30 * DAY, 365 * DAY];
const MAX_CHART_POINTS: i64 = 200;
const CHART_SIZES: [i64; 7] = [60, 5 * 60, 15 * 60, HOUR, 6 * HOUR, DAY, 7 * DAY];

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, Enum)]
pub enum Period {
    #[default]
    #[serde(rename = "24h")]
    Day,
    #[serde(rename = "7d")]
    Week,
    #[serde(rename = "30d")]
    Month,
    #[serde(rename = "custom")]
    Custom,
}

#[laravel::query]
#[derive(Serialize)]
pub struct ListFilters {
    #[default]
    pub period: Period,
    pub from: Option<Date>,
    pub to: Option<Date>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Window {
    pub from: Timestamp,
    pub to: Timestamp,
    pub bars_start: Timestamp,
    pub bar_seconds: i64,
    pub bar_count: i64,
}

impl Window {
    pub fn new(period: Period, from: Option<Date>, to: Option<Date>, now: Timestamp) -> laravel::Result<Self> {
        let seconds = match (period, from, to) {
            (Period::Custom, Some(from), Some(to)) if from <= to => return Self::between(from, to, now),
            (Period::Week, _, _) => 7 * DAY,
            (Period::Month, _, _) => 30 * DAY,
            _ => DAY,
        };

        Self::last(seconds, now, bar_seconds_for(seconds, &BAR_SIZES, MAX_BARS))
    }

    pub fn chart(seconds: i64, min_point_seconds: i64, now: Timestamp) -> laravel::Result<Self> {
        let sizes: Vec<i64> = CHART_SIZES
            .into_iter()
            .filter(|size| *size >= min_point_seconds)
            .collect();

        Self::last(seconds, now, bar_seconds_for(seconds, &sizes, MAX_CHART_POINTS))
    }

    pub fn daily(days: i64, now: Timestamp) -> laravel::Result<Self> {
        Self::last(days * DAY, now, DAY)
    }

    fn last(seconds: i64, now: Timestamp, bar_seconds: i64) -> laravel::Result<Self> {
        let bar_count = ((seconds + bar_seconds - 1) / bar_seconds).max(1);

        Ok(Self {
            from: now - seconds.seconds(),
            to: now,
            bars_start: start_of(now, bar_seconds)? - ((bar_count - 1) * bar_seconds).seconds(),
            bar_seconds,
            bar_count,
        })
    }

    fn between(from: Date, to: Date, now: Timestamp) -> laravel::Result<Self> {
        let from = from.to_zoned_datetime(TimeZone::UTC)?.timestamp();
        let to = to.tomorrow()?.to_zoned_datetime(TimeZone::UTC)?.timestamp();
        let seconds = to.as_second() - from.as_second();
        let bar_seconds = bar_seconds_for(seconds, &BAR_SIZES, MAX_BARS);

        Ok(Self {
            from,
            to: to.min(now),
            bars_start: from,
            bar_seconds,
            bar_count: (seconds + bar_seconds - 1) / bar_seconds,
        })
    }

    pub fn bars_end(&self) -> Timestamp {
        self.bars_start + (self.bar_count * self.bar_seconds).seconds()
    }
}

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
    pub ends_at: Timestamp,
    pub status: BarStatus,
    pub latency_ms: Option<i32>,
}

#[derive(Serialize)]
pub struct MonitorRow {
    #[serde(flatten)]
    pub monitor: Monitor,
    pub uptime: Option<f64>,
    pub bars: Vec<Bar>,
    pub maintenance_until: Option<Timestamp>,
    #[serde(skip)]
    pub period: Uptime,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Overview {
    pub uptime: Option<f64>,
    pub incidents: usize,
    pub downtime_seconds: i64,
}

#[derive(Debug, Clone, PartialEq, db::FromRow)]
pub struct Bucket {
    pub monitor_id: u64,
    pub bucket: i64,
    pub checks: i64,
    pub latency_ms: Option<f64>,
}

#[derive(db::FromRow)]
struct FirstCheck {
    monitor_id: u64,
    first_checked_at: Timestamp,
}

pub async fn monitor_rows(window: &Window, now: Timestamp) -> laravel::Result<Vec<MonitorRow>> {
    let monitors = Monitor::query().order_by(Monitor::name).get().await?;

    rows_for(monitors, window, now).await
}

pub async fn rows_for(monitors: Vec<Monitor>, window: &Window, now: Timestamp) -> laravel::Result<Vec<MonitorRow>> {
    let data_start = window.from.min(window.bars_start);

    let buckets = buckets(window, None).await?;

    let mut buckets_by_monitor: HashMap<u64, Vec<Bucket>> = HashMap::new();
    for bucket in buckets {
        buckets_by_monitor.entry(bucket.monitor_id).or_default().push(bucket);
    }

    let mut incidents_by_monitor: HashMap<u64, Vec<Incident>> = HashMap::new();
    for incident in Incident::query()
        .filter(Incident::resolved_at.is_null() | Incident::resolved_at.gt(data_start))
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

    let maintenance = maintenance_ends(now).await?;

    Ok(monitors
        .into_iter()
        .map(|monitor| {
            let buckets = buckets_by_monitor.remove(&monitor.id).unwrap_or_default();
            let incidents = incidents_by_monitor.remove(&monitor.id).unwrap_or_default();
            let first_check_at = first_check_by_monitor.get(&monitor.id).copied();

            let period = uptime_between(&incidents, first_check_at, window.from, window.to, now);

            MonitorRow {
                uptime: period.percent,
                bars: bars(window, &buckets, &incidents, now),
                maintenance_until: maintenance.get(&monitor.id).copied(),
                monitor,
                period,
            }
        })
        .collect())
}

pub fn overview(rows: &[MonitorRow]) -> Overview {
    let active: Vec<&MonitorRow> = rows.iter().filter(|row| !row.monitor.paused).collect();
    let percents: Vec<f64> = active.iter().filter_map(|row| row.period.percent).collect();

    Overview {
        uptime: if percents.is_empty() {
            None
        } else {
            Some(percents.iter().sum::<f64>() / percents.len() as f64)
        },
        incidents: active.iter().map(|row| row.period.incidents).sum(),
        downtime_seconds: active.iter().map(|row| row.period.downtime_seconds).sum(),
    }
}

pub async fn latest_incidents(limit: u64) -> laravel::Result<Vec<Incident>> {
    Incident::query()
        .with(Incident::monitor)
        .order_by(db::raw!("resolved_at is null").desc())
        .order_by(Incident::started_at.desc())
        .limit(limit)
        .get()
        .await
}

pub async fn buckets(window: &Window, monitor_id: Option<u64>) -> laravel::Result<Vec<Bucket>> {
    let start = window.bars_start.as_second();
    let size = window.bar_seconds;
    let mut checks_in_window = db::table("checks")
        .select((
            "monitor_id",
            "latency_ms",
            db::raw!("floor((extract(epoch from checked_at) - {start}) / {size})::bigint").alias("bucket"),
        ))
        .filter(col("checked_at").ge(window.bars_start) & col("checked_at").lt(window.bars_end()));

    if let Some(monitor_id) = monitor_id {
        checks_in_window = checks_in_window.filter(col("monitor_id").eq(monitor_id));
    }

    db::table(db::sub(checks_in_window, "checks_in_window"))
        .select((
            "monitor_id",
            "bucket",
            col("*").count().alias("checks"),
            db::raw!("avg(latency_ms)::float8").alias("latency_ms"),
        ))
        .group_by(["monitor_id", "bucket"])
        .get()
        .await
}

pub fn bars(window: &Window, buckets: &[Bucket], incidents: &[Incident], now: Timestamp) -> Vec<Bar> {
    (0..window.bar_count)
        .map(|index| {
            let starts_at = window.bars_start + (index * window.bar_seconds).seconds();
            let ends_at = starts_at + window.bar_seconds.seconds();
            let bucket = buckets.iter().find(|bucket| bucket.bucket == index);

            let down = incidents
                .iter()
                .any(|incident| incident.started_at < ends_at && incident.resolved_at.unwrap_or(now) > starts_at);

            let status = match bucket {
                _ if down => BarStatus::Down,
                Some(bucket) if bucket.checks > 0 => BarStatus::Up,
                _ => BarStatus::NoData,
            };

            Bar {
                starts_at,
                ends_at,
                status,
                latency_ms: bucket
                    .and_then(|bucket| bucket.latency_ms)
                    .map(|latency| latency.round() as i32),
            }
        })
        .collect()
}

fn bar_seconds_for(seconds: i64, sizes: &[i64], max: i64) -> i64 {
    sizes
        .iter()
        .copied()
        .find(|size| (seconds + size - 1) / size <= max)
        .or_else(|| sizes.last().copied())
        .unwrap_or(seconds)
}

fn start_of(timestamp: Timestamp, seconds: i64) -> laravel::Result<Timestamp> {
    let second = timestamp.as_second();

    Ok(Timestamp::from_second(second - second.rem_euclid(seconds))?)
}
