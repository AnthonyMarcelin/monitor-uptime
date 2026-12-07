use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Check, Incident, Monitor};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Uptime {
    pub percent: Option<f64>,
    pub incidents: usize,
    pub downtime_seconds: i64,
    pub mtbf_seconds: Option<i64>,
}

impl Monitor {
    pub async fn uptime(&self, from: Timestamp, to: Timestamp) -> laravel::Result<Uptime> {
        let first_check = Check::query()
            .filter(Check::monitor_id.eq(self.id))
            .order_by(Check::checked_at)
            .first()
            .await?;

        let incidents = Incident::query()
            .filter(
                Incident::monitor_id.eq(self.id)
                    & Incident::started_at.lt(to)
                    & (Incident::resolved_at.is_null() | Incident::resolved_at.gt(from)),
            )
            .get()
            .await?;

        Ok(uptime_between(
            &incidents,
            first_check.map(|check| check.checked_at),
            from,
            to,
            Timestamp::now(),
        ))
    }
}

pub fn uptime_between(
    incidents: &[Incident],
    first_check_at: Option<Timestamp>,
    from: Timestamp,
    to: Timestamp,
    now: Timestamp,
) -> Uptime {
    let no_data = Uptime {
        percent: None,
        incidents: 0,
        downtime_seconds: 0,
        mtbf_seconds: None,
    };

    let Some(first_check_at) = first_check_at else {
        return no_data;
    };

    let start = from.max(first_check_at);
    let end = to.min(now);
    let period_seconds = end.duration_since(start).as_secs();

    if period_seconds <= 0 {
        return no_data;
    }

    let overlaps: Vec<i64> = incidents
        .iter()
        .map(|incident| {
            let incident_start = incident.started_at.max(start);
            let incident_end = incident.resolved_at.unwrap_or(now).min(end);

            incident_end.duration_since(incident_start).as_secs().max(0)
        })
        .filter(|seconds| *seconds > 0)
        .collect();

    let downtime_seconds: i64 = overlaps.iter().sum();
    let incidents = overlaps.len();

    Uptime {
        percent: Some(100.0 * (1.0 - downtime_seconds as f64 / period_seconds as f64)),
        incidents,
        downtime_seconds,
        mtbf_seconds: (period_seconds - downtime_seconds).checked_div(incidents as i64),
    }
}
