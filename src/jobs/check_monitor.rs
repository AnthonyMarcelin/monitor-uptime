use laravel::container::Inject;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;

use crate::models::{Monitor, MonitorKind};
use crate::monitor_state::record_result;
use crate::services::{CheckResult, Checker};

#[derive(Queueable)]
pub struct CheckMonitor {
    pub monitor: Monitor,
}

#[job]
impl CheckMonitor {
    async fn handle(self, checker: Inject<Checker>) -> laravel::Result<()> {
        let monitor = self.monitor;

        let result = match monitor.kind {
            MonitorKind::Http => checker.check(&monitor).await,
            MonitorKind::Port => checker.check_port(&monitor).await,
            MonitorKind::Ping => checker.check_ping(&monitor).await,
            MonitorKind::Dns => checker.check_dns(&monitor).await,
            MonitorKind::Heartbeat => CheckResult::failed(missed_heartbeat(&monitor)),
        };

        record_result(monitor, result, Timestamp::now()).await
    }
}

fn missed_heartbeat(monitor: &Monitor) -> String {
    let minutes = (monitor.interval_seconds + monitor.grace_seconds) / 60;

    if minutes >= 60 && minutes % 60 == 0 {
        format!("No heartbeat received within {} h", minutes / 60)
    } else {
        format!("No heartbeat received within {minutes} min")
    }
}
