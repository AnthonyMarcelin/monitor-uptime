use laravel::time::Timestamp;

use crate::models::{Monitor, MonitorKind};
use crate::monitor_state::record_result;
use crate::services::CheckResult;

pub async fn ping(monitor: Monitor) -> laravel::Result<&'static str> {
    if monitor.kind != MonitorKind::Heartbeat {
        laravel::abort!(404);
    }

    if !monitor.paused {
        record_result(monitor, CheckResult::passed(), Timestamp::now()).await?;
    }

    Ok("OK")
}
