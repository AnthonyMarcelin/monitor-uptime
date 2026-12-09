use app::mail::WeeklyReportEmail;
use app::models::{AlertContact, AlertKind, Incident, Monitor};
use app::weekly_report::{send_weekly_report, weekly_report};
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, Unit};

fn now() -> Timestamp {
    Timestamp::now().round(Unit::Microsecond).expect("a recent time rounds")
}

async fn monitor(name: &str, first_checked_at: Timestamp) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: name,
        url: "https://example.com",
        first_checked_at: Some(first_checked_at),
    })
    .await
}

async fn contact(name: &str, kind: AlertKind, target: &str, enabled: bool) -> laravel::Result<AlertContact> {
    create!(AlertContact {
        name: name,
        kind: kind,
        target: target,
        enabled: enabled,
    })
    .await
}

#[laravel::test]
async fn the_report_sums_up_each_monitor_over_the_week(_app: Application) -> laravel::Result<()> {
    let to = now();
    let shop = monitor("Shop", to - 240.hours()).await?;
    monitor("Blog", to - 240.hours()).await?;
    create!(Incident {
        monitor_id: shop.id,
        started_at: to - 48.hours(),
        resolved_at: Some(to - 47.hours()),
        cause: Some("Status 503 is outside 200-299"),
    })
    .await?;

    let report = weekly_report(to).await?;

    assert_eq!(report.incidents, 1);
    assert_eq!(report.monitors.len(), 2);
    assert_eq!(report.monitors[0].name, "Blog");
    assert_eq!(report.monitors[0].uptime, "100.00 %");
    assert_eq!(report.monitors[0].incidents, 0);
    assert_eq!(report.monitors[1].name, "Shop");
    assert_eq!(report.monitors[1].uptime, "99.40 %");
    assert_eq!(report.monitors[1].incidents, 1);
    assert_eq!(report.monitors[1].downtime, "1 h");

    Ok(())
}

#[laravel::test]
async fn the_report_goes_to_enabled_email_contacts_only(_app: Application) -> laravel::Result<()> {
    monitor("Shop", now() - 240.hours()).await?;
    contact("Anthony", AlertKind::Email, "anthony@example.com", true).await?;
    contact("Old address", AlertKind::Email, "old@example.com", false).await?;
    contact("Phone", AlertKind::Ntfy, "https://ntfy.sh/topic", true).await?;
    let mail = mail::fake();

    send_weekly_report().await?;

    mail.assert_sent_times::<WeeklyReportEmail>(1);
    mail.assert_sent_where::<WeeklyReportEmail>(|sent| {
        sent.has_to("anthony@example.com")
            && sent.subject() == "Weekly uptime report"
            && sent
                .html()
                .is_some_and(|html| html.contains("Shop") && html.contains("100.00 %"))
    });

    Ok(())
}

#[laravel::test]
async fn no_email_contact_means_no_report(_app: Application) -> laravel::Result<()> {
    monitor("Shop", now() - 240.hours()).await?;
    let mail = mail::fake();

    send_weekly_report().await?;

    mail.assert_nothing_sent();

    Ok(())
}
