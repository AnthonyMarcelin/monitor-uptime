use laravel::mail::Mailable;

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
