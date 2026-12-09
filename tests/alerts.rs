use app::jobs::CheckMonitor;
use app::models::{AlertContact, AlertKind, Monitor};
use app::notifications::{AgentContext, MonitorDown, MonitorUp, Ntfy, human_duration, split_topic_url};
use laravel::http::{Method, client};
use laravel::model::create;
use laravel::notification;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;

fn agent() -> AgentContext {
    AgentContext {
        incident_id: Some(1),
        monitor_id: 1,
        repository: None,
        agent_notes: None,
        api_url: "http://localhost:8000/api/monitors/1".to_string(),
        failed_check: None,
        recent_checks: Vec::new(),
    }
}

async fn create_monitor(down_confirmations: i16) -> laravel::Result<Monitor> {
    create!(Monitor {
        name: "Example",
        url: "https://example.com",
        down_confirmations: down_confirmations,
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

async fn run_check(app: &Application, id: u64) -> laravel::Result<Monitor> {
    let monitor = Monitor::find_or_fail(id).await?;
    app.job(CheckMonitor { monitor }).await.assert_succeeded();
    Monitor::find_or_fail(id).await
}

#[laravel::test]
async fn a_confirmed_down_alerts_the_enabled_contacts_of_that_monitor(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let _http = client::fake().with("example.com", 503);
    let email = contact("Anthony", AlertKind::Email, "anthony@example.com", true).await?;
    let phone = contact("Phone", AlertKind::Ntfy, "https://ntfy.sh/monitor-uptime", true).await?;
    let muted = contact("Muted", AlertKind::Email, "muted@example.com", false).await?;
    let elsewhere = contact("Elsewhere", AlertKind::Email, "elsewhere@example.com", true).await?;
    let monitor = create_monitor(1).await?;
    monitor.alert_contacts().attach([&email, &phone, &muted]).await?;

    run_check(&app, monitor.id).await?;

    notifications.assert_sent_times::<MonitorDown>(2);
    notifications.assert_sent_to_where::<MonitorDown>(&email, |sent| {
        sent.queued()
            && sent.message::<Ntfy>().is_none()
            && sent.mail().is_some_and(|mail| mail.subject() == "Example is down")
    });
    notifications.assert_sent_to_where::<MonitorDown>(&phone, |sent| {
        sent.mail().is_none()
            && sent.message::<Ntfy>().is_some_and(|message| {
                message.title == "Example is down"
                    && message.message == "Status 503 is outside 200-299"
                    && message.priority == 5
                    && message.tags == ["red_circle"]
                    && message
                        .click
                        .as_deref()
                        .is_some_and(|link| link.ends_with(&format!("/monitors/{}", monitor.id)))
            })
    });
    notifications.assert_not_sent_to::<MonitorDown>(&muted);
    notifications.assert_not_sent_to::<MonitorDown>(&elsewhere);

    Ok(())
}

#[laravel::test]
async fn an_unconfirmed_failure_sends_nothing(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let _http = client::fake().with("example.com", client::sequence().push(200).push(500));
    let email = contact("Anthony", AlertKind::Email, "anthony@example.com", true).await?;
    let monitor = create_monitor(2).await?;
    monitor.alert_contacts().attach(&email).await?;

    run_check(&app, monitor.id).await?;
    run_check(&app, monitor.id).await?;

    notifications.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_lasting_down_alerts_only_once(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let _http = client::fake().with("example.com", 500);
    let email = contact("Anthony", AlertKind::Email, "anthony@example.com", true).await?;
    let monitor = create_monitor(1).await?;
    monitor.alert_contacts().attach(&email).await?;

    run_check(&app, monitor.id).await?;
    run_check(&app, monitor.id).await?;
    run_check(&app, monitor.id).await?;

    notifications.assert_sent_times::<MonitorDown>(1);

    Ok(())
}

#[laravel::test]
async fn recovering_sends_the_downtime(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let _http = client::fake().with("example.com", client::sequence().push(500).push(200));
    let email = contact("Anthony", AlertKind::Email, "anthony@example.com", true).await?;
    let monitor = create_monitor(1).await?;
    monitor.alert_contacts().attach(&email).await?;

    run_check(&app, monitor.id).await?;
    let mut down = Monitor::find_or_fail(monitor.id).await?;
    laravel::model::update!(down {
        status_changed_at: Some(Timestamp::now() - 95.minutes()),
    })
    .await?;
    let monitor = run_check(&app, monitor.id).await?;

    notifications.assert_sent_to_where::<MonitorUp>(&email, |sent| {
        sent.notification().downtime_seconds / 60 == 95
            && sent.mail().is_some_and(|mail| mail.subject() == "Example is back up")
    });
    assert_eq!(monitor.failure_streak, 0);

    Ok(())
}

#[laravel::test]
async fn the_first_check_up_sends_nothing(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let _http = client::fake().with("example.com", 200);
    let email = contact("Anthony", AlertKind::Email, "anthony@example.com", true).await?;
    let monitor = create_monitor(1).await?;
    monitor.alert_contacts().attach(&email).await?;

    run_check(&app, monitor.id).await?;

    notifications.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn without_contacts_a_down_still_succeeds(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let _http = client::fake().with("example.com", 500);
    let monitor = create_monitor(1).await?;

    run_check(&app, monitor.id).await?;

    notifications.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn the_ntfy_channel_publishes_json_to_the_server(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with("ntfy.example.com", 200);
    let phone = contact("Phone", AlertKind::Ntfy, "https://ntfy.example.com/alerts", true).await?;

    notification::to(&phone)
        .send(MonitorDown {
            monitor_name: "Boutique é".to_string(),
            monitor_url: "https://shop.example.com".to_string(),
            link: "http://localhost:8000/monitors/1".to_string(),
            cause: Some("Timed out after 30 s".to_string()),
            started_at: Timestamp::now(),
            agent: agent(),
        })
        .await?;

    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.url().trim_end_matches('/') == "https://ntfy.example.com"
            && request.data()["topic"] == "alerts"
            && request.data()["title"] == "Boutique é is down"
            && request.data()["priority"] == 5
            && request.data()["click"] == "http://localhost:8000/monitors/1"
    });

    Ok(())
}

#[test]
fn topic_urls_split_into_server_and_topic() {
    assert_eq!(
        split_topic_url("https://ntfy.sh/alerts"),
        Some(("https://ntfy.sh", "alerts"))
    );
    assert_eq!(
        split_topic_url("https://example.com/ntfy/alerts/"),
        Some(("https://example.com/ntfy", "alerts"))
    );
    assert_eq!(split_topic_url("https://ntfy.sh/"), None);
    assert_eq!(split_topic_url("ntfy.sh/alerts"), None);
}

#[test]
fn durations_read_like_the_ui() {
    assert_eq!(human_duration(30), "less than a minute");
    assert_eq!(human_duration(95 * 60), "1 h 35 min");
    assert_eq!(human_duration(2 * 3600), "2 h");
    assert_eq!(human_duration(26 * 3600 + 60), "1 d 2 h");
}
