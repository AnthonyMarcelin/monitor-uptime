use laravel::mail::{Address, Mailable};
use laravel::notification;
use laravel::notification::{Receives, ReceivesMail, ReceivesSlack};
use laravel::slack::{Message, Route};
use laravel::time::Timestamp;

use crate::mail::{MonitorDownEmail, MonitorUpEmail, TestAlertEmail};
use crate::models::{AlertContact, AlertKind, Monitor};
use crate::notifications::formats::AlertText;
use crate::notifications::{
    AgentContext, Hook, HookMessage, HookRoute, Ntfy, NtfyMessage, WebhookEvent, WebhookMonitor, WebhookPayload,
};

const TEST_TITLE: &str = "Test alert from monitor-uptime";

pub struct MonitorDown {
    pub monitor_name: String,
    pub monitor_url: String,
    pub link: String,
    pub cause: Option<String>,
    pub started_at: Timestamp,
    pub agent: AgentContext,
}

pub struct MonitorUp {
    pub monitor_name: String,
    pub monitor_url: String,
    pub link: String,
    pub downtime_seconds: i64,
    pub agent: AgentContext,
}

#[notification]
impl MonitorDown {
    fn mail(&self, _contact: &AlertContact) -> impl Mailable {
        MonitorDownEmail {
            monitor_name: self.monitor_name.clone(),
            monitor_url: self.monitor_url.clone(),
            link: self.link.clone(),
            cause: self.body().to_string(),
            started_at: self.started_at.strftime("%Y-%m-%d %H:%M UTC").to_string(),
        }
    }

    #[via(Ntfy)]
    fn ntfy(&self, _contact: &AlertContact) -> NtfyMessage {
        NtfyMessage {
            title: self.title(),
            message: self.body().to_string(),
            priority: 5,
            tags: vec!["red_circle".to_string()],
            click: Some(self.link.clone()),
        }
    }

    fn slack(&self, _contact: &AlertContact) -> Message {
        self.text().slack()
    }

    #[via(Hook)]
    fn hook(&self, _contact: &AlertContact) -> HookMessage {
        self.text().hook(WebhookPayload {
            monitor: Some(WebhookMonitor::new(&self.monitor_name, &self.monitor_url, &self.link)),
            cause: self.cause.clone(),
            started_at: Some(self.started_at),
            agent: Some(self.agent.clone()),
            ..WebhookPayload::new(WebhookEvent::Down, self.title())
        })
    }
}

impl MonitorDown {
    fn title(&self) -> String {
        format!("{} is down", self.monitor_name)
    }

    fn body(&self) -> &str {
        self.cause.as_deref().unwrap_or("Unknown cause")
    }

    fn text(&self) -> AlertText {
        AlertText::new("🔴", self.title(), self.body(), Some(&self.link))
    }
}

#[notification]
impl MonitorUp {
    fn mail(&self, _contact: &AlertContact) -> impl Mailable {
        MonitorUpEmail {
            monitor_name: self.monitor_name.clone(),
            monitor_url: self.monitor_url.clone(),
            link: self.link.clone(),
            downtime: human_duration(self.downtime_seconds),
        }
    }

    #[via(Ntfy)]
    fn ntfy(&self, _contact: &AlertContact) -> NtfyMessage {
        NtfyMessage {
            title: self.title(),
            message: self.body(),
            priority: 3,
            tags: vec!["green_circle".to_string()],
            click: Some(self.link.clone()),
        }
    }

    fn slack(&self, _contact: &AlertContact) -> Message {
        self.text().slack()
    }

    #[via(Hook)]
    fn hook(&self, _contact: &AlertContact) -> HookMessage {
        self.text().hook(WebhookPayload {
            monitor: Some(WebhookMonitor::new(&self.monitor_name, &self.monitor_url, &self.link)),
            downtime_seconds: Some(self.downtime_seconds),
            agent: Some(self.agent.clone()),
            ..WebhookPayload::new(WebhookEvent::Up, self.title())
        })
    }
}

impl MonitorUp {
    fn title(&self) -> String {
        format!("{} is back up", self.monitor_name)
    }

    fn body(&self) -> String {
        format!("Down for {}", human_duration(self.downtime_seconds))
    }

    fn text(&self) -> AlertText {
        AlertText::new("🟢", self.title(), &self.body(), Some(&self.link))
    }
}

pub struct TestAlert;

#[notification]
impl TestAlert {
    fn mail(&self, contact: &AlertContact) -> impl Mailable {
        TestAlertEmail {
            contact_name: contact.name.clone(),
        }
    }

    #[via(Ntfy)]
    fn ntfy(&self, contact: &AlertContact) -> NtfyMessage {
        NtfyMessage {
            title: TEST_TITLE.to_string(),
            message: test_body(contact),
            priority: 3,
            tags: vec!["white_check_mark".to_string()],
            click: None,
        }
    }

    fn slack(&self, contact: &AlertContact) -> Message {
        test_text(contact).slack()
    }

    #[via(Hook)]
    fn hook(&self, contact: &AlertContact) -> HookMessage {
        test_text(contact).hook(WebhookPayload::new(WebhookEvent::Test, test_body(contact)))
    }
}

fn test_body(contact: &AlertContact) -> String {
    format!("Alerts for {} arrive here.", contact.name)
}

fn test_text(contact: &AlertContact) -> AlertText {
    AlertText::new("✅", TEST_TITLE.to_string(), &test_body(contact), None)
}

impl ReceivesMail for AlertContact {
    fn mail_address(&self) -> Option<Address> {
        (self.kind == AlertKind::Email).then(|| Address::new(&self.target).with_name(&self.name))
    }
}

impl Receives<Ntfy> for AlertContact {
    fn route(&self) -> Option<String> {
        (self.kind == AlertKind::Ntfy).then(|| self.target.clone())
    }
}

impl ReceivesSlack for AlertContact {
    fn slack_route(&self) -> Option<Route> {
        (self.kind == AlertKind::Slack).then(|| Route::webhook(&self.target))
    }
}

impl Receives<Hook> for AlertContact {
    fn route(&self) -> Option<HookRoute> {
        let target = self.target.clone();

        match self.kind {
            AlertKind::Discord => Some(HookRoute::Discord(target)),
            AlertKind::Telegram => Some(HookRoute::Telegram(target)),
            AlertKind::Webhook => Some(HookRoute::Webhook {
                url: target,
                secret: self.secret.clone(),
            }),
            _ => None,
        }
    }
}

pub async fn alert_monitor_contacts<N>(monitor: &Monitor, alert: N) -> laravel::Result<()>
where
    N: notification::Notification<AlertContact>,
{
    let contacts = monitor
        .alert_contacts()
        .query()
        .filter(AlertContact::enabled.eq(true))
        .get()
        .await?;

    if !contacts.is_empty() {
        notification::to(contacts.as_slice()).queue(alert).await?;
    }

    Ok(())
}

pub fn human_duration(seconds: i64) -> String {
    let minutes = seconds / 60;

    if minutes < 1 {
        return "less than a minute".to_string();
    }

    let (days, hours, minutes) = (minutes / 1440, minutes / 60 % 24, minutes % 60);

    match (days, hours, minutes) {
        (0, 0, m) => format!("{m} min"),
        (0, h, 0) => format!("{h} h"),
        (0, h, m) => format!("{h} h {m} min"),
        (d, 0, _) => format!("{d} d"),
        (d, h, _) => format!("{d} d {h} h"),
    }
}
