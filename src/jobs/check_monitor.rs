use laravel::container::Inject;
use laravel::db;
use laravel::model::{create, update};
use laravel::notification;
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;

use crate::http::handlers::monitors;
use crate::models::{AlertContact, Check, Incident, Monitor, MonitorStatus};
use crate::notifications::{MonitorDown, MonitorUp};
use crate::services::Checker;

const RECHECK_AFTER_SECONDS: i64 = 30;

#[derive(Queueable)]
pub struct CheckMonitor {
    pub monitor: Monitor,
}

#[job]
impl CheckMonitor {
    async fn handle(self, checker: Inject<Checker>) -> laravel::Result<()> {
        let mut monitor = self.monitor;
        let result = checker.check(&monitor).await;
        let now = Timestamp::now();

        let (status, failure_streak) = next_state(&monitor, result.up);

        let next_check_at = if !result.up && status != Some(MonitorStatus::Down) {
            let recheck_at = now + RECHECK_AFTER_SECONDS.seconds();
            Some(
                monitor
                    .next_check_at
                    .map_or(recheck_at, |planned| planned.min(recheck_at)),
            )
        } else {
            monitor.next_check_at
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
                    update!(Incident::query().filter(
                        Incident::monitor_id.eq(monitor.id) & Incident::resolved_at.is_null()
                    ) {
                        resolved_at: Some(now),
                    })
                    .await?;

                    let down_since = monitor.status_changed_at.unwrap_or(now);
                    alert(
                        &monitor,
                        MonitorUp {
                            monitor_name: monitor.name.clone(),
                            monitor_url: monitor.url.clone(),
                            link: route!(monitors::show, monitor.id)?,
                            downtime_seconds: now.as_second() - down_since.as_second(),
                        },
                    )
                    .await?;

                    Some(now)
                }
                (old, Some(MonitorStatus::Down)) if old != Some(MonitorStatus::Down) => {
                    let first_failure = first_failure(monitor.id, failure_streak).await?;

                    create!(Incident {
                        monitor_id: monitor.id,
                        started_at: first_failure.checked_at,
                        cause: first_failure.error.clone(),
                    })
                    .await?;

                    alert(
                        &monitor,
                        MonitorDown {
                            monitor_name: monitor.name.clone(),
                            monitor_url: monitor.url.clone(),
                            link: route!(monitors::show, monitor.id)?,
                            cause: first_failure.error.clone(),
                            started_at: first_failure.checked_at,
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
            })
            .await?;

            Ok(())
        })
        .await?;

        Ok(())
    }
}

fn next_state(monitor: &Monitor, up: bool) -> (Option<MonitorStatus>, i16) {
    if up {
        return (Some(MonitorStatus::Up), 0);
    }

    let failure_streak = monitor.failure_streak.saturating_add(1);

    if failure_streak >= monitor.down_confirmations {
        (Some(MonitorStatus::Down), failure_streak)
    } else {
        (monitor.status, failure_streak)
    }
}

async fn alert<N>(monitor: &Monitor, alert: N) -> laravel::Result<()>
where
    N: notification::Notification<AlertContact>,
{
    let contacts = monitor
        .alert_contacts()
        .query()
        .filter(AlertContact::enabled.eq(true))
        .get()
        .await?;

    if !contacts.is_empty() {
        notification::to(contacts.as_slice()).queue(alert).await?;
    }

    Ok(())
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
