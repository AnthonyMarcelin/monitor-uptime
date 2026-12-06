use laravel::container::Inject;
use laravel::model::create;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;

use crate::models::{Check, Monitor};
use crate::services::Checker;

#[derive(Queueable)]
pub struct CheckMonitor {
    pub monitor: Monitor,
}

#[job]
impl CheckMonitor {
    async fn handle(self, checker: Inject<Checker>) -> laravel::Result<()> {
        let result = checker.check(&self.monitor).await;

        create!(Check {
            monitor_id: self.monitor.id,
            checked_at: Timestamp::now(),
            up: result.up,
            status_code: result.status_code,
            latency_ms: result.latency_ms,
            error: result.error,
        })
        .await?;

        Ok(())
    }
}
