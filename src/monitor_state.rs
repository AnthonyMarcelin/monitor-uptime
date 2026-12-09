use laravel::db;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::http::handlers::{api, monitors};
use crate::models::{Check, Incident, Monitor, MonitorKind, MonitorStatus};
use crate::notifications::{AgentContext, MonitorDown, MonitorUp, WebhookCheck, alert_monitor_contacts};
use crate::services::CheckResult;

const RECHECK_AFTER_SECONDS: i64 = 30;
const AGENT_RECENT_CHECKS: u64 = 10;

pub fn heartbeat_deadline(interval_seconds: i32, grace_seconds: i32, now: Timestamp) -> Timestamp {
    now + (i64::from(interval_seconds) + i64::from(grace_seconds)).seconds()
}

pub async fn record_result(mut monitor: Monitor, result: CheckResult, now: Timestamp) -> laravel::Result<()> {
    let (status, failure_streak) = next_state(&monitor, result.up);

    let next_check_at = match monitor.kind {
        MonitorKind::Heartbeat if result.up => {
            Some(heartbeat_deadline(monitor.interval_seconds, monitor.grace_seconds, now))
        }
        MonitorKind::Http | MonitorKind::Port | MonitorKind::Ping | MonitorKind::Dns
            if !result.up && status != Some(MonitorStatus::Down) =>
        {
            let recheck_at = now + RECHECK_AFTER_SECONDS.seconds();
            Some(
                monitor
                    .next_check_at
                    .map_or(recheck_at, |planned| planned.min(recheck_at)),
            )
        }
        _ => monitor.next_check_at,
    };

    db::transaction(async |_tx| {
        create!(Check {
            monitor_id: monitor.id,
            checked_at: now,
            up: result.up,
            status_code: result.status_code,
            latency_ms: result.latency_ms,
            error: result.error.clone(),
        })
        .await?;

        let status_changed_at = match (monitor.status, status) {
            (Some(MonitorStatus::Down), Some(MonitorStatus::Up)) => {
                let incident = Incident::query()
                    .filter(Incident::monitor_id.eq(monitor.id) & Incident::resolved_at.is_null())
                    .first()
                    .await?;

                update!(Incident::query().filter(
                    Incident::monitor_id.eq(monitor.id) & Incident::resolved_at.is_null()
                ) {
                    resolved_at: Some(now),
                })
                .await?;

                let down_since = monitor.status_changed_at.unwrap_or(now);
                alert_monitor_contacts(
                    &monitor,
                    MonitorUp {
                        monitor_name: monitor.name.clone(),
                        monitor_url: monitor.target(),
                        link: route!(monitors::show, monitor.id)?,
                        downtime_seconds: now.as_second() - down_since.as_second(),
                        agent: agent_context(&monitor, incident.map(|incident| incident.id), None).await?,
                    },
                )
                .await?;

                Some(now)
            }
            (old, Some(MonitorStatus::Down)) if old != Some(MonitorStatus::Down) => {
                let first_failure = first_failure(monitor.id, failure_streak).await?;

                let incident = create!(Incident {
                    monitor_id: monitor.id,
                    started_at: first_failure.checked_at,
                    cause: first_failure.error.clone(),
                })
                .await?;

                alert_monitor_contacts(
                    &monitor,
                    MonitorDown {
                        monitor_name: monitor.name.clone(),
                        monitor_url: monitor.target(),
                        link: route!(monitors::show, monitor.id)?,
                        cause: first_failure.error.clone(),
                        started_at: first_failure.checked_at,
                        agent: agent_context(&monitor, Some(incident.id), Some(&first_failure)).await?,
                    },
                )
                .await?;

                Some(first_failure.checked_at)
            }
            (old, new) if old != new => Some(now),
            _ => monitor.status_changed_at,
        };

        update!(monitor {
            status: status,
            failure_streak: failure_streak,
            status_changed_at: status_changed_at,
            next_check_at: next_check_at,
            first_checked_at: monitor.first_checked_at.or(Some(now)),
        })
        .await?;

        Ok(())
    })
    .await
}

fn next_state(monitor: &Monitor, up: bool) -> (Option<MonitorStatus>, i16) {
    if up {
        return (Some(MonitorStatus::Up), 0);
    }

    let failure_streak = monitor.failure_streak.saturating_add(1);
    let confirmations = match monitor.kind {
        MonitorKind::Http | MonitorKind::Port | MonitorKind::Ping | MonitorKind::Dns => monitor.down_confirmations,
        MonitorKind::Heartbeat => 1,
    };

    if failure_streak >= confirmations {
        (Some(MonitorStatus::Down), failure_streak)
    } else {
        (monitor.status, failure_streak)
    }
}

async fn first_failure(monitor_id: u64, failure_streak: i16) -> laravel::Result<Check> {
    let streak = Check::query()
        .filter(Check::monitor_id.eq(monitor_id))
        .order_by(Check::id.desc())
        .limit(u64::try_from(failure_streak).unwrap_or(1))
        .get()
        .await?;

    Ok(streak.into_iter().last().expect("the failing check was just inserted"))
}

async fn agent_context(
    monitor: &Monitor,
    incident_id: Option<u64>,
    failed_check: Option<&Check>,
) -> laravel::Result<AgentContext> {
    let recent_checks = Check::query()
        .filter(Check::monitor_id.eq(monitor.id))
        .order_by(Check::id.desc())
        .limit(AGENT_RECENT_CHECKS)
        .get()
        .await?;

    Ok(AgentContext {
        incident_id,
        monitor_id: monitor.id,
        repository: monitor.repository.clone(),
        agent_notes: monitor.agent_notes.clone(),
        api_url: route!(api::monitor, monitor.id)?,
        failed_check: failed_check.map(WebhookCheck::from),
        recent_checks: recent_checks.iter().map(WebhookCheck::from).collect(),
    })
}
