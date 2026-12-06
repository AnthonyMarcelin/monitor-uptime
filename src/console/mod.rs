mod create_user;
mod inspire;

use laravel::model::update;
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use laravel::time::Timestamp;

use crate::jobs::{CheckCertificate, CheckMonitor};
use crate::models::Monitor;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();

    schedule
        .call(dispatch_due_checks)
        .name("dispatch-due-checks")
        .every_ten_seconds();

    schedule
        .call(dispatch_due_certificate_checks)
        .name("dispatch-due-certificate-checks")
        .every_minute();
}

const CERTIFICATE_CHECK_HOURS: i64 = 24;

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

pub async fn dispatch_due_certificate_checks() -> laravel::Result<()> {
    let now = Timestamp::now();
    let checked_before = now - CERTIFICATE_CHECK_HOURS.hours();

    let monitors = Monitor::query()
        .filter(
            Monitor::paused.eq(false)
                & (Monitor::ssl_checked_at.is_null() | Monitor::ssl_checked_at.le(checked_before)),
        )
        .get()
        .await?;

    for mut monitor in monitors {
        update!(monitor {
            ssl_checked_at: Some(now)
        })
        .await?;

        CheckCertificate { monitor }.dispatch().await?;
    }

    Ok(())
}
