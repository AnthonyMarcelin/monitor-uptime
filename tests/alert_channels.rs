use app::jobs::CheckMonitor;
use app::models::{AlertContact, AlertKind, Monitor, User};
use app::notifications::{
    AgentContext, ExpiryKind, ExpiryReminder, Hook, HookRoute, MonitorDown, MonitorUp, TestAlert, WebhookEvent,
};
use laravel::http::{Method, client};
use laravel::model::create;
use laravel::notification::{self, Receives, Slack};
use laravel::testing::prelude::*;

async fn create_account() -> laravel::Result<User> {
    create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await
}

async fn contact(name: &str, kind: AlertKind, target: &str) -> laravel::Result<AlertContact> {
    create!(AlertContact {
        name: name,
        kind: kind,
        target: target,
        enabled: true,
    })
    .await
}

fn down(cause: &str) -> MonitorDown {
    MonitorDown {
        monitor_name: "Shop_v2".to_string(),
        monitor_url: "https://shop.example.com".to_string(),
        link: "http://localhost:8000/monitors/1".to_string(),
        cause: Some(cause.to_string()),
        started_at: "2026-12-07T10:00:00Z".parse().expect("a valid timestamp"),
        agent: agent(),
    }
}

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

fn form(kind: &'static str, target: &'static str) -> Vec<(&'static str, &'static str)> {
    vec![
        ("name", "Team"),
        ("kind", kind),
        ("target", target),
        ("enabled", "true"),
    ]
}

fn with_telegram_token() -> Application {
    app::testing::configure()
        .with_env("TELEGRAM_BOT_TOKEN", "123:secret")
        .create()
}

fn without_telegram_token() -> Application {
    app::testing::configure().with_env("TELEGRAM_BOT_TOKEN", "").create()
}

#[laravel::test]
async fn contacts_are_created_for_each_new_channel(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let cases = [
        (
            "slack",
            "https://hooks.slack.com/services/T000/B000/XXXX",
            AlertKind::Slack,
        ),
        ("discord", "https://discord.com/api/webhooks/1/abc", AlertKind::Discord),
        ("telegram", "-1001234567890", AlertKind::Telegram),
        ("telegram", "@status_channel", AlertKind::Telegram),
        ("webhook", "http://n8n.local:5678/webhook/uptime", AlertKind::Webhook),
    ];

    for (kind, target, expected) in cases {
        app.post("/alert-contacts")
            .acting_as(&user)
            .form(form(kind, target))
            .await
            .assert_redirect_to("/alert-contacts");

        let contact = AlertContact::query()
            .filter(AlertContact::target.eq(target))
            .first()
            .await?
            .expect("the contact was stored");
        assert_eq!(contact.kind, expected);
    }

    Ok(())
}

#[laravel::test]
async fn each_channel_checks_its_destination(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let cases = [
        form("slack", "https://example.com/hook"),
        form("slack", "http://hooks.slack.com/services/T000/B000/XXXX"),
        form("discord", "https://discord.com/channels/1/2"),
        form("discord", "not a url"),
        form("telegram", "@abc"),
        form("telegram", "my channel"),
        form("telegram", "-"),
        form("webhook", "ftp://example.com/hook"),
        form("webhook", "example.com/hook"),
    ];

    for form in cases {
        app.post("/alert-contacts")
            .acting_as(&user)
            .from("/alert-contacts/create")
            .form(form)
            .await
            .assert_redirect_back_with_errors(&["target"]);
    }

    assert!(AlertContact::all().await?.is_empty());

    Ok(())
}

#[laravel::test]
async fn each_kind_gets_its_own_route(_app: Application) -> laravel::Result<()> {
    let email = contact("Mail", AlertKind::Email, "anthony@example.com").await?;
    let slack = contact("Slack", AlertKind::Slack, "https://hooks.slack.com/services/T/B/X").await?;
    let discord = contact("Discord", AlertKind::Discord, "https://discord.com/api/webhooks/1/a").await?;
    let telegram = contact("Telegram", AlertKind::Telegram, "42").await?;
    let webhook = contact("n8n", AlertKind::Webhook, "https://n8n.example.com/hook").await?;

    let route = |contact: &AlertContact| Receives::<Hook>::route(contact);
    assert_eq!(route(&email), None);
    assert_eq!(route(&slack), None);
    assert_eq!(
        route(&discord),
        Some(HookRoute::Discord("https://discord.com/api/webhooks/1/a".to_string()))
    );
    assert_eq!(route(&telegram), Some(HookRoute::Telegram("42".to_string())));
    assert_eq!(
        route(&webhook),
        Some(HookRoute::Webhook {
            url: "https://n8n.example.com/hook".to_string(),
            secret: None,
        })
    );
    assert!(Receives::<Slack>::route(&slack).is_some());
    assert!(Receives::<Slack>::route(&discord).is_none());

    Ok(())
}

#[laravel::test]
async fn a_confirmed_down_reaches_each_contact_on_its_own_channel(app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let _http = client::fake().with("example.com", 503);
    let slack = contact("Slack", AlertKind::Slack, "https://hooks.slack.com/services/T/B/X").await?;
    let discord = contact("Discord", AlertKind::Discord, "https://discord.com/api/webhooks/1/a").await?;
    let monitor = create!(Monitor {
        name: "Example",
        url: "https://example.com",
        down_confirmations: 1,
    })
    .await?;
    monitor.alert_contacts().attach([&slack, &discord]).await?;

    let monitor = Monitor::find_or_fail(monitor.id).await?;
    app.job(CheckMonitor { monitor }).await.assert_succeeded();

    notifications.assert_sent_times::<MonitorDown>(2);
    notifications.assert_sent_to_where::<MonitorDown>(&slack, |sent| {
        sent.mail().is_none()
            && sent.message::<Hook>().is_none()
            && sent
                .message::<Slack>()
                .is_some_and(|message| message.text() == "🔴 Example is down: Status 503 is outside 200-299")
    });
    notifications.assert_sent_to_where::<MonitorDown>(&discord, |sent| {
        sent.message::<Slack>().is_none()
            && sent
                .message::<Hook>()
                .is_some_and(|message| message.webhook.cause.as_deref() == Some("Status 503 is outside 200-299"))
    });

    Ok(())
}

#[laravel::test]
async fn down_messages_are_formatted_for_each_service(_app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let discord = contact("Discord", AlertKind::Discord, "https://discord.com/api/webhooks/1/a").await?;

    notification::to(&discord).send(down("Body *too* small")).await?;

    notifications.assert_sent_to_where::<MonitorDown>(&discord, |sent| {
        sent.message::<Hook>().is_some_and(|message| {
            message.discord == "🔴 **Shop\\_v2 is down**\nBody \\*too\\* small\n<http://localhost:8000/monitors/1>"
                && message.telegram == "🔴 Shop_v2 is down\nBody *too* small\nhttp://localhost:8000/monitors/1"
                && message.webhook.event == WebhookEvent::Down
                && message.webhook.message == "Shop_v2 is down"
                && message.webhook.monitor.as_ref().is_some_and(|monitor| {
                    monitor.name == "Shop_v2"
                        && monitor.url == "https://shop.example.com"
                        && monitor.link == "http://localhost:8000/monitors/1"
                })
                && message.webhook.started_at == Some("2026-12-07T10:00:00Z".parse().unwrap())
        })
    });

    Ok(())
}

#[laravel::test]
async fn up_and_test_messages_say_what_happened(_app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let webhook = contact("n8n", AlertKind::Webhook, "https://n8n.example.com/hook").await?;

    notification::to(&webhook)
        .send(MonitorUp {
            monitor_name: "Shop".to_string(),
            monitor_url: "https://shop.example.com".to_string(),
            link: "http://localhost:8000/monitors/1".to_string(),
            downtime_seconds: 3900,
            agent: agent(),
        })
        .await?;
    notification::to(&webhook).send(TestAlert).await?;

    notifications.assert_sent_to_where::<MonitorUp>(&webhook, |sent| {
        sent.message::<Hook>().is_some_and(|message| {
            message.telegram == "🟢 Shop is back up\nDown for 1 h 5 min\nhttp://localhost:8000/monitors/1"
                && message.webhook.event == WebhookEvent::Up
                && message.webhook.downtime_seconds == Some(3900)
        })
    });
    notifications.assert_sent_to_where::<TestAlert>(&webhook, |sent| {
        sent.message::<Hook>().is_some_and(|message| {
            message.telegram == "✅ Test alert from monitor-uptime\nAlerts for n8n arrive here."
                && message.webhook.event == WebhookEvent::Test
                && message.webhook.monitor.is_none()
        })
    });

    Ok(())
}

#[laravel::test]
async fn a_long_cause_still_fits_discord_with_its_link(_app: Application) -> laravel::Result<()> {
    let notifications = notification::fake();
    let discord = contact("Discord", AlertKind::Discord, "https://discord.com/api/webhooks/1/a").await?;

    notification::to(&discord).send(down(&"x".repeat(5000))).await?;

    notifications.assert_sent_to_where::<MonitorDown>(&discord, |sent| {
        sent.message::<Hook>().is_some_and(|message| {
            message.discord.chars().count() == 2000
                && message.discord.ends_with("\n<http://localhost:8000/monitors/1>")
                && message.telegram.chars().count() == 4096
        })
    });

    Ok(())
}

#[laravel::test]
async fn slack_posts_to_the_incoming_webhook(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with("hooks.slack.com", 200);
    let slack = contact("Slack", AlertKind::Slack, "https://hooks.slack.com/services/T/B/X").await?;

    notification::to(&slack).send(down("Timed out after 30 s")).await?;

    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.url() == "https://hooks.slack.com/services/T/B/X"
            && request.data()["text"] == "🔴 Shop_v2 is down: Timed out after 30 s"
    });

    Ok(())
}

#[laravel::test]
async fn discord_posts_the_content_to_the_webhook(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with("discord.com", 204);
    let discord = contact("Discord", AlertKind::Discord, "https://discord.com/api/webhooks/1/a").await?;

    notification::to(&discord).send(down("Timed out after 30 s")).await?;

    http.assert_sent(|request| {
        request.method() == Method::POST
            && request.url() == "https://discord.com/api/webhooks/1/a"
            && request.data()["content"]
                == "🔴 **Shop\\_v2 is down**\nTimed out after 30 s\n<http://localhost:8000/monitors/1>"
    });

    Ok(())
}

#[laravel::test]
async fn the_webhook_receives_the_json_payload(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with("n8n.example.com", 200);
    let webhook = contact("n8n", AlertKind::Webhook, "https://n8n.example.com/hook").await?;

    notification::to(&webhook).send(down("Timed out after 30 s")).await?;

    http.assert_sent(|request| {
        let data = request.data();

        request.url() == "https://n8n.example.com/hook"
            && data["event"] == "down"
            && data["message"] == "Shop_v2 is down"
            && data["cause"] == "Timed out after 30 s"
            && data["monitor"]["name"] == "Shop_v2"
            && data["monitor"]["link"] == "http://localhost:8000/monitors/1"
            && data["started_at"] == "2026-12-07T10:00:00Z"
            && data["downtime_seconds"].is_null()
    });

    Ok(())
}

#[laravel::test]
async fn expiry_reminders_reach_the_webhook_with_the_date(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with("n8n.example.com", 200);
    let webhook = contact("n8n", AlertKind::Webhook, "https://n8n.example.com/hook").await?;

    notification::to(&webhook)
        .send(ExpiryReminder {
            monitor_name: "Shop".to_string(),
            monitor_url: "https://shop.example.com".to_string(),
            link: "http://localhost:8000/monitors/1".to_string(),
            kind: ExpiryKind::Ssl,
            expires_at: "2026-12-21T00:00:00Z".parse().expect("a valid timestamp"),
            days_left: 14,
        })
        .await?;

    http.assert_sent(|request| {
        let data = request.data();

        data["event"] == "ssl_expiry"
            && data["message"] == "Shop: SSL certificate expires in 14 days"
            && data["expires_at"] == "2026-12-21T00:00:00Z"
            && data["monitor"]["url"] == "https://shop.example.com"
    });

    Ok(())
}

#[laravel::test(app = with_telegram_token)]
async fn telegram_sends_through_the_bot_api(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with("api.telegram.org", 200);
    let telegram = contact("Telegram", AlertKind::Telegram, "-1001234567890").await?;

    notification::to(&telegram).send(down("Timed out after 30 s")).await?;

    http.assert_sent(|request| {
        let data = request.data();

        request.url() == "https://api.telegram.org/bot123:secret/sendMessage"
            && data["chat_id"] == "-1001234567890"
            && data["text"] == "🔴 Shop_v2 is down\nTimed out after 30 s\nhttp://localhost:8000/monitors/1"
            && data["disable_web_page_preview"] == true
    });

    Ok(())
}

#[laravel::test(app = without_telegram_token)]
async fn telegram_without_a_bot_token_fails_without_sending(_app: Application) -> laravel::Result<()> {
    let http = client::fake().with("api.telegram.org", 200);
    let telegram = contact("Telegram", AlertKind::Telegram, "42").await?;

    let result = notification::to(&telegram).send(down("Timed out after 30 s")).await;

    assert!(result.is_err());
    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_test_alert_to_discord_shows_success(app: Application) -> laravel::Result<()> {
    let http = client::fake().with("discord.com", 204);
    let user = create_account().await?;
    let discord = contact("Discord", AlertKind::Discord, "https://discord.com/api/webhooks/1/a").await?;

    app.post(format!("/alert-contacts/{}/test", discord.id))
        .acting_as(&user)
        .from("/alert-contacts")
        .follow_redirects()
        .await
        .assert_inertia()
        .flash("toast.kind", "success")
        .flash("toast.message", "Test alert sent to Discord.");

    http.assert_sent(|request| {
        request.data()["content"] == "✅ **Test alert from monitor-uptime**\nAlerts for Discord arrive here."
    });

    Ok(())
}

#[laravel::test(app = with_telegram_token)]
async fn the_forms_know_when_telegram_is_ready(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;
    let telegram = contact("Telegram", AlertKind::Telegram, "42").await?;

    app.get("/alert-contacts/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("telegram_ready", true);

    app.get(format!("/alert-contacts/{}/edit", telegram.id))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("telegram_ready", true);

    Ok(())
}

#[laravel::test(app = without_telegram_token)]
async fn the_forms_warn_when_telegram_has_no_token(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.get("/alert-contacts/create")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("telegram_ready", false);

    Ok(())
}
