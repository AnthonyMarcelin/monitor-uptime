use app::jobs::CheckDomain;
use app::models::{AlertContact, AlertKind, Monitor};
use app::notifications::{ExpiryKind, ExpiryReminder, Ntfy, Reminder, days_left, next_reminder};
use laravel::http::client::{self, HttpFake};
use laravel::model::create;
use laravel::notification;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::json;

#[test]
fn reminders_follow_the_thresholds() {
    assert_eq!(next_reminder(45, None), Reminder::Reset);
    assert_eq!(next_reminder(31, Some(7)), Reminder::Reset);
    assert_eq!(next_reminder(30, None), Reminder::Send(30));
    assert_eq!(next_reminder(20, Some(30)), Reminder::Keep);
    assert_eq!(next_reminder(12, Some(30)), Reminder::Send(14));
    assert_eq!(next_reminder(3, None), Reminder::Send(7));
    assert_eq!(next_reminder(1, Some(7)), Reminder::Send(1));
    assert_eq!(next_reminder(-5, Some(1)), Reminder::Send(0));
    assert_eq!(next_reminder(-6, Some(0)), Reminder::Keep);
}

#[test]
fn days_left_rounds_down() {
    let now: Timestamp = "2026-12-01T12:00:00Z".parse().unwrap();

    assert_eq!(days_left("2026-12-11T13:00:00Z".parse().unwrap(), now), 10);
    assert_eq!(days_left("2026-12-02T11:00:00Z".parse().unwrap(), now), 0);
    assert_eq!(days_left("2026-12-01T09:00:00Z".parse().unwrap(), now), -1);
}

#[test]
fn headlines_read_naturally() {
    let reminder = |kind, days_left| ExpiryReminder {
        monitor_name: "Shop".to_string(),
        monitor_url: "https://shop.example.com".to_string(),
        link: "http://localhost:8000/monitors/1".to_string(),
        kind,
        expires_at: Timestamp::now(),
        days_left,
    };

    assert_eq!(
        reminder(ExpiryKind::Ssl, 14).headline(),
        "SSL certificate expires in 14 days"
    );
    assert_eq!(reminder(ExpiryKind::Domain, 1).headline(), "Domain expires tomorrow");
    assert_eq!(reminder(ExpiryKind::Ssl, 0).headline(), "SSL certificate expires today");
    assert_eq!(reminder(ExpiryKind::Domain, -2).headline(), "Domain has expired");
}

fn registry_expiring_in(hours: i64) -> HttpFake {
    let expires_at = Timestamp::now() + hours.hours();

    client::fake()
        .with(
            "data.iana.org/rdap/dns.json",
            json!({ "services": [[["com"], ["https://rdap.registry.test/"]]] }),
        )
        .with(
            "rdap.registry.test/domain/example.com",
            json!({ "events": [{ "eventAction": "expiration", "eventDate": expires_at.to_string() }] }),
        )
}

async fn monitor_with_contacts(reminded_days: Option<i16>) -> laravel::Result<(Monitor, AlertContact, AlertContact)> {
    let email = create!(AlertContact {
        name: "Anthony",
        kind: AlertKind::Email,
        target: "anthony@example.com",
    })
    .await?;
    let phone = create!(AlertContact {
        name: "Phone",
        kind: AlertKind::Ntfy,
        target: "https://ntfy.sh/alerts",
    })
    .await?;
    let monitor = create!(Monitor {
        name: "Shop",
        url: "https://example.com",
        domain_reminded_days: reminded_days,
    })
    .await?;
    monitor.alert_contacts().attach([&email, &phone]).await?;

    Ok((monitor, email, phone))
}

async fn run(app: &Application, id: u64) -> laravel::Result<Monitor> {
    let monitor = Monitor::find_or_fail(id).await?;
    app.job(CheckDomain { monitor }).await.assert_succeeded();
    Monitor::find_or_fail(id).await
}

#[laravel::test]
async fn a_close_expiry_reminds_the_contacts_once(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let _http = registry_expiring_in(10 * 24 + 1);
    let (monitor, email, phone) = monitor_with_contacts(None).await?;

    let monitor = run(&app, monitor.id).await?;
    assert_eq!(monitor.domain_reminded_days, Some(14));

    run(&app, monitor.id).await?;

    notifications.assert_sent_times::<ExpiryReminder>(2);
    notifications.assert_sent_to_where::<ExpiryReminder>(&email, |sent| {
        sent.queued()
            && sent
                .mail()
                .is_some_and(|mail| mail.subject() == "Shop: Domain expires in 10 days")
    });
    notifications.assert_sent_to_where::<ExpiryReminder>(&phone, |sent| {
        sent.message::<Ntfy>().is_some_and(|message| {
            message.title == "Shop: Domain expires in 10 days"
                && message.priority == 3
                && message.message.starts_with("Expiry date: ")
                && message
                    .click
                    .as_deref()
                    .is_some_and(|link| link.ends_with(&format!("/monitors/{}", monitor.id)))
        })
    });

    Ok(())
}

#[laravel::test]
async fn the_next_threshold_sends_an_urgent_reminder(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let _http = registry_expiring_in(3 * 24 + 1);
    let (monitor, _, phone) = monitor_with_contacts(Some(14)).await?;

    let monitor = run(&app, monitor.id).await?;

    assert_eq!(monitor.domain_reminded_days, Some(7));
    notifications.assert_sent_to_where::<ExpiryReminder>(&phone, |sent| {
        sent.message::<Ntfy>()
            .is_some_and(|message| message.title == "Shop: Domain expires in 3 days" && message.priority == 4)
    });

    Ok(())
}

#[laravel::test]
async fn a_renewal_resets_the_reminders(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let _http = registry_expiring_in(200 * 24);
    let (monitor, _, _) = monitor_with_contacts(Some(7)).await?;

    let monitor = run(&app, monitor.id).await?;

    assert_eq!(monitor.domain_reminded_days, None);
    notifications.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_registry_error_keeps_the_reminder_state(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let _http = client::fake().with("data.iana.org/rdap/dns.json", 503);
    let (monitor, _, _) = monitor_with_contacts(Some(7)).await?;

    let monitor = run(&app, monitor.id).await?;

    assert!(monitor.domain_error.is_some());
    assert_eq!(monitor.domain_reminded_days, Some(7));
    notifications.assert_nothing_sent();

    Ok(())
}
