mod create_user;
mod inspire;

use laravel::model::update;
use laravel::prelude::*;
use laravel::schedule::{self, Schedule};
use laravel::time::{Timestamp, Weekday};

use crate::jobs::{CheckCertificate, CheckDomain, CheckMonitor};
use crate::maintenance::maintenance_ends;
use crate::models::{Check, Monitor, MonitorKind};
use crate::public_status::BAR_DAYS;
use crate::weekly_report::send_weekly_report;

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();

    schedule
        .call(dispatch_due_checks)
        .name("dispatch-due-checks")
        .every_ten_seconds();

    schedule
        .call(dispatch_due_expiry_checks)
        .name("dispatch-due-expiry-checks")
        .every_minute();

    schedule.call(prune_checks).name("prune-checks").daily();

    schedule
        .call(send_weekly_report)
        .name("weekly-report")
        .weekly_on(Weekday::Monday, "07:00");
}

const EXPIRY_CHECK_HOURS: i64 = 24;
pub const CHECK_RETENTION_DAYS: i64 = BAR_DAYS;

pub async fn dispatch_due_checks() -> laravel::Result<()> {
    let now = Timestamp::now();

    let monitors = Monitor::query()
        .filter(Monitor::paused.eq(false) & (Monitor::next_check_at.is_null() | Monitor::next_check_at.le(now)))
        .get()
        .await?;

    let maintenance = maintenance_ends(now).await?;

    for mut monitor in monitors {
        if let Some(end) = maintenance.get(&monitor.id) {
            let resume_at = match monitor.kind {
                MonitorKind::Heartbeat => *end + i64::from(monitor.grace_seconds).seconds(),
                MonitorKind::Http | MonitorKind::Port | MonitorKind::Ping | MonitorKind::Dns => *end,
            };
            update!(monitor {
                next_check_at: Some(resume_at)
            })
            .await?;

            continue;
        }

        let next_check_at = now + monitor.interval_seconds.seconds();
        update!(monitor {
            next_check_at: Some(next_check_at)
        })
        .await?;

        CheckMonitor { monitor }.dispatch().await?;
    }

    Ok(())
}

pub async fn dispatch_due_expiry_checks() -> laravel::Result<()> {
    let now = Timestamp::now();
    let checked_before = now - EXPIRY_CHECK_HOURS.hours();

    let monitors = Monitor::query()
        .filter(
            Monitor::paused.eq(false)
                & Monitor::kind.eq(MonitorKind::Http)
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

    let monitors = Monitor::query()
        .filter(
            Monitor::paused.eq(false)
                & Monitor::kind.eq(MonitorKind::Http)
                & (Monitor::domain_checked_at.is_null() | Monitor::domain_checked_at.le(checked_before)),
        )
        .get()
        .await?;

    for mut monitor in monitors {
        update!(monitor {
            domain_checked_at: Some(now)
        })
        .await?;

        CheckDomain { monitor }.dispatch().await?;
    }

    Ok(())
}

pub async fn prune_checks() -> laravel::Result<()> {
    let cutoff = Timestamp::now() - (CHECK_RETENTION_DAYS * 24).hours();

    Check::query().filter(Check::checked_at.lt(cutoff)).delete().await?;

    Ok(())
}
