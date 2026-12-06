use laravel::container::Inject;
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;

use crate::models::{Check, Monitor, MonitorStatus};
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

        create!(Check {
            monitor_id: monitor.id,
            checked_at: now,
            up: result.up,
            status_code: result.status_code,
            latency_ms: result.latency_ms,
            error: result.error,
        })
        .await?;

        let (status, failure_streak) = next_state(&monitor, result.up);

        let status_changed_at = if status != monitor.status {
            Some(now)
        } else {
            monitor.status_changed_at
        };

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

        update!(monitor {
            status: status,
            failure_streak: failure_streak,
            status_changed_at: status_changed_at,
            next_check_at: next_check_at,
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
