use laravel::mail::Mailable;
use serde::Serialize;

pub mod brevo;

#[derive(Mailable)]
#[mail(subject = "{monitor_name} is down", view = "mail.monitor-down")]
pub struct MonitorDownEmail {
    pub monitor_name: String,
    pub monitor_url: String,
    pub link: String,
    pub cause: String,
    pub started_at: String,
}

#[derive(Mailable)]
#[mail(subject = "{monitor_name} is back up", view = "mail.monitor-up")]
pub struct MonitorUpEmail {
    pub monitor_name: String,
    pub monitor_url: String,
    pub link: String,
    pub downtime: String,
}

#[derive(Mailable)]
#[mail(subject = "Test alert from monitor-uptime", view = "mail.test-alert")]
pub struct TestAlertEmail {
    pub contact_name: String,
}

#[derive(Mailable)]
#[mail(subject = "{monitor_name}: {headline}", view = "mail.expiry-reminder")]
pub struct ExpiryReminderEmail {
    pub monitor_name: String,
    pub headline: String,
    pub expires_at: String,
    pub link: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct WeeklyReportRow {
    pub name: String,
    pub uptime: String,
    pub incidents: usize,
    pub downtime: String,
}

#[derive(Clone, Mailable)]
#[mail(subject = "Weekly uptime report", view = "mail.weekly-report")]
pub struct WeeklyReportEmail {
    pub period: String,
    pub monitors: Vec<WeeklyReportRow>,
    pub incidents: usize,
    pub link: String,
}
