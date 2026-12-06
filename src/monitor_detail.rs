use laravel::db::{self, col};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{Incident, Monitor};
use crate::monitor_rows::{Bar, Window, bars, buckets};
use crate::uptime::Uptime;

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;
const UPTIME_PERIODS: [(&str, i64); 4] = [("24h", DAY), ("7d", 7 * DAY), ("30d", 30 * DAY), ("365d", 365 * DAY)];

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, Enum)]
pub enum LatencyPeriod {
    #[serde(rename = "1h")]
    Hour,
    #[default]
    #[serde(rename = "24h")]
    Day,
    #[serde(rename = "7d")]
    Week,
    #[serde(rename = "30d")]
    Month,
}

impl LatencyPeriod {
    fn seconds(self) -> i64 {
        match self {
            Self::Hour => HOUR,
            Self::Day => DAY,
            Self::Week => 7 * DAY,
            Self::Month => 30 * DAY,
        }
    }
}

#[laravel::query]
pub struct DetailFilters {
    #[default]
    pub latency: LatencyPeriod,
}

#[derive(Debug, Serialize)]
pub struct PeriodUptime {
    pub period: &'static str,
    #[serde(flatten)]
    pub uptime: Uptime,
}

#[derive(Debug, Serialize)]
pub struct Latency {
    pub period: LatencyPeriod,
    pub points: Vec<Bar>,
    pub average_ms: Option<i32>,
    pub min_ms: Option<i32>,
    pub max_ms: Option<i32>,
}

#[derive(db::FromRow)]
struct LatencyStats {
    average_ms: Option<f64>,
    min_ms: Option<i32>,
    max_ms: Option<i32>,
}

pub async fn uptimes(monitor: &Monitor, now: Timestamp) -> laravel::Result<Vec<PeriodUptime>> {
    let mut result = Vec::new();

    for (period, seconds) in UPTIME_PERIODS {
        result.push(PeriodUptime {
            period,
            uptime: monitor.uptime(now - seconds.seconds(), now).await?,
        });
    }

    Ok(result)
}

pub async fn latency(
    monitor_id: u64,
    interval_seconds: i64,
    period: LatencyPeriod,
    now: Timestamp,
) -> laravel::Result<Latency> {
    let window = Window::chart(period.seconds(), interval_seconds, now)?;
    let buckets = buckets(&window, Some(monitor_id)).await?;

    let incidents = Incident::query()
        .filter(
            Incident::monitor_id.eq(monitor_id)
                & Incident::started_at.lt(window.bars_end())
                & (Incident::resolved_at.is_null() | Incident::resolved_at.gt(window.bars_start)),
        )
        .get()
        .await?;

    let stats: Vec<LatencyStats> = db::table("checks")
        .select((
            db::raw!("avg(latency_ms)::float8").alias("average_ms"),
            col("latency_ms").min().alias("min_ms"),
            col("latency_ms").max().alias("max_ms"),
        ))
        .filter(col("monitor_id").eq(monitor_id) & col("checked_at").ge(window.from))
        .get()
        .await?;
    let stats = stats.into_iter().next();

    Ok(Latency {
        period,
        points: bars(&window, &buckets, &incidents, now),
        average_ms: stats
            .as_ref()
            .and_then(|stats| stats.average_ms)
            .map(|average| average.round() as i32),
        min_ms: stats.as_ref().and_then(|stats| stats.min_ms),
        max_ms: stats.as_ref().and_then(|stats| stats.max_ms),
    })
}
