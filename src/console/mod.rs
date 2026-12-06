mod create_user;
mod inspire;

use laravel::model::update;
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use laravel::time::Timestamp;

use crate::jobs::CheckMonitor;
use crate::models::Monitor;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();

    schedule
        .call(dispatch_due_checks)
        .name("dispatch-due-checks")
        .every_ten_seconds();
}

pub async fn dispatch_due_checks() -> laravel::Result<()> {
    let now = Timestamp::now();

    let monitors = Monitor::query()
        .filter(Monitor::paused.eq(false) & (Monitor::next_check_at.is_null() | Monitor::next_check_at.le(now)))
        .get()
        .await?;

    for mut monitor in monitors {
        let next_check_at = now + monitor.interval_seconds.seconds();
        update!(monitor {
            next_check_at: Some(next_check_at)
        })
        .await?;

        CheckMonitor { monitor }.dispatch().await?;
    }

    Ok(())
}
