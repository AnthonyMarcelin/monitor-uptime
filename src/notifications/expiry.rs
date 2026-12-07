use laravel::mail::Mailable;
use laravel::notification;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::http::handlers::monitors;
use crate::mail::ExpiryReminderEmail;
use crate::models::{AlertContact, Monitor};
use crate::notifications::formats::AlertText;
use crate::notifications::{
    Hook, HookMessage, Ntfy, NtfyMessage, WebhookEvent, WebhookMonitor, WebhookPayload, alert_monitor_contacts,
};
use laravel::slack::Message;

pub const REMINDER_DAYS: [i16; 5] = [30, 14, 7, 1, 0];

#[derive(Debug, PartialEq)]
pub enum Reminder {
    Reset,
    Keep,
    Send(i16),
}

pub fn days_left(expires_at: Timestamp, now: Timestamp) -> i64 {
    (expires_at.as_second() - now.as_second()).div_euclid(86_400)
}

pub fn next_reminder(days_left: i64, last_reminded: Option<i16>) -> Reminder {
    let Some(threshold) = REMINDER_DAYS
        .iter()
        .rev()
        .find(|&&days| days_left <= i64::from(days))
        .copied()
    else {
        return Reminder::Reset;
    };

    match last_reminded {
        Some(last) if last <= threshold => Reminder::Keep,
        _ => Reminder::Send(threshold),
    }
}

#[derive(Clone, Copy)]
pub enum ExpiryKind {
    Ssl,
    Domain,
}

impl ExpiryKind {
    fn label(self) -> &'static str {
        match self {
            ExpiryKind::Ssl => "SSL certificate",
            ExpiryKind::Domain => "Domain",
        }
    }
}

pub struct ExpiryReminder {
    pub monitor_name: String,
    pub monitor_url: String,
    pub link: String,
    pub kind: ExpiryKind,
    pub expires_at: Timestamp,
    pub days_left: i64,
}

impl ExpiryReminder {
    pub fn headline(&self) -> String {
        let label = self.kind.label();

        match self.days_left {
            ..0 => format!("{label} has expired"),
            0 => format!("{label} expires today"),
            1 => format!("{label} expires tomorrow"),
            days => format!("{label} expires in {days} days"),
        }
    }

    fn date(&self) -> String {
        self.expires_at.strftime("%Y-%m-%d %H:%M UTC").to_string()
    }

    fn title(&self) -> String {
        format!("{}: {}", self.monitor_name, self.headline())
    }

    fn body(&self) -> String {
        format!("Expiry date: {}", self.date())
    }

    fn text(&self) -> AlertText {
        AlertText::new("⚠️", self.title(), &self.body(), Some(&self.link))
    }
}

#[notification]
impl ExpiryReminder {
    fn mail(&self, _contact: &AlertContact) -> impl Mailable {
        ExpiryReminderEmail {
            monitor_name: self.monitor_name.clone(),
            headline: self.headline(),
            expires_at: self.date(),
            link: self.link.clone(),
        }
    }

    #[via(Ntfy)]
    fn ntfy(&self, _contact: &AlertContact) -> NtfyMessage {
        NtfyMessage {
            title: self.title(),
            message: self.body(),
            priority: if self.days_left <= 7 { 4 } else { 3 },
            tags: vec!["warning".to_string()],
            click: Some(self.link.clone()),
        }
    }

    fn slack(&self, _contact: &AlertContact) -> Message {
        self.text().slack()
    }

    #[via(Hook)]
    fn hook(&self, _contact: &AlertContact) -> HookMessage {
        let event = match self.kind {
            ExpiryKind::Ssl => WebhookEvent::SslExpiry,
            ExpiryKind::Domain => WebhookEvent::DomainExpiry,
        };

        self.text().hook(WebhookPayload {
            monitor: Some(WebhookMonitor::new(&self.monitor_name, &self.monitor_url, &self.link)),
            expires_at: Some(self.expires_at),
            ..WebhookPayload::new(event, self.title())
        })
    }
}

pub async fn remind(
    monitor: &Monitor,
    kind: ExpiryKind,
    expires_at: Timestamp,
    last_reminded: Option<i16>,
) -> laravel::Result<Option<i16>> {
    let days_left = days_left(expires_at, Timestamp::now());

    match next_reminder(days_left, last_reminded) {
        Reminder::Reset => Ok(None),
        Reminder::Keep => Ok(last_reminded),
        Reminder::Send(threshold) => {
            alert_monitor_contacts(
                monitor,
                ExpiryReminder {
                    monitor_name: monitor.name.clone(),
                    monitor_url: monitor.target(),
                    link: route!(monitors::show, monitor.id)?,
                    kind,
                    expires_at,
                    days_left,
                },
            )
            .await?;

            Ok(Some(threshold))
        }
    }
}
