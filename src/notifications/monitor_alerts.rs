use laravel::mail::{Address, Mailable};
use laravel::notification;
use laravel::notification::{Receives, ReceivesMail};
use laravel::time::Timestamp;

use crate::mail::{MonitorDownEmail, MonitorUpEmail, TestAlertEmail};
use crate::models::{AlertContact, AlertKind, Monitor};
use crate::notifications::{Ntfy, NtfyMessage};

pub struct MonitorDown {
    pub monitor_name: String,
    pub monitor_url: String,
    pub link: String,
    pub cause: Option<String>,
    pub started_at: Timestamp,
}

pub struct MonitorUp {
    pub monitor_name: String,
    pub monitor_url: String,
    pub link: String,
    pub downtime_seconds: i64,
}

#[notification]
impl MonitorDown {
    fn mail(&self, _contact: &AlertContact) -> impl Mailable {
        MonitorDownEmail {
            monitor_name: self.monitor_name.clone(),
            monitor_url: self.monitor_url.clone(),
            link: self.link.clone(),
            cause: self.cause.clone().unwrap_or_else(|| "Unknown cause".to_string()),
            started_at: self.started_at.strftime("%Y-%m-%d %H:%M UTC").to_string(),
        }
    }

    #[via(Ntfy)]
    fn ntfy(&self, _contact: &AlertContact) -> NtfyMessage {
        NtfyMessage {
            title: format!("{} is down", self.monitor_name),
            message: self.cause.clone().unwrap_or_else(|| "Unknown cause".to_string()),
            priority: 5,
            tags: vec!["red_circle".to_string()],
            click: Some(self.link.clone()),
        }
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
            title: format!("{} is back up", self.monitor_name),
            message: format!("Down for {}", human_duration(self.downtime_seconds)),
            priority: 3,
            tags: vec!["green_circle".to_string()],
            click: Some(self.link.clone()),
        }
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
            title: "Test alert from monitor-uptime".to_string(),
            message: format!("Alerts for {} arrive here.", contact.name),
            priority: 3,
            tags: vec!["white_check_mark".to_string()],
            click: None,
        }
    }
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
