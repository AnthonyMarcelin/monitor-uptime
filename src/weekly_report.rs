use laravel::mail::{self, Address};
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::http::handlers::monitors;
use crate::mail::{WeeklyReportEmail, WeeklyReportRow};
use crate::models::{AlertContact, AlertKind, Monitor};
use crate::notifications::human_duration;

pub const REPORT_DAYS: i64 = 7;

pub async fn send_weekly_report() -> laravel::Result<()> {
    let contacts = AlertContact::query()
        .filter(AlertContact::kind.eq(AlertKind::Email) & AlertContact::enabled.eq(true))
        .get()
        .await?;

    if contacts.is_empty() {
        return Ok(());
    }

    let report = weekly_report(Timestamp::now()).await?;

    for contact in contacts {
        mail::to(Address::new(&contact.target).with_name(&contact.name))
            .send(report.clone())
            .await?;
    }

    Ok(())
}

pub async fn weekly_report(to: Timestamp) -> laravel::Result<WeeklyReportEmail> {
    let from = to - (REPORT_DAYS * 24).hours();
    let mut rows = Vec::new();
    let mut incidents = 0;

    for monitor in Monitor::query().order_by(Monitor::name).get().await? {
        let uptime = monitor.uptime(from, to).await?;
        incidents += uptime.incidents;
        rows.push(WeeklyReportRow {
            name: monitor.name,
            uptime: uptime
                .percent
                .map_or_else(|| "No data".to_string(), |percent| format!("{percent:.2} %")),
            incidents: uptime.incidents,
            downtime: human_duration(uptime.downtime_seconds),
        });
    }

    Ok(WeeklyReportEmail {
        period: format!("Last {REPORT_DAYS} days"),
        monitors: rows,
        incidents,
        link: route!(monitors::index)?,
    })
}
