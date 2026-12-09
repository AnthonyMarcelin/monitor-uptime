use laravel::container::Inject;
use laravel::model::update;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;

use crate::models::Monitor;
use crate::notifications::{ExpiryKind, remind};
use crate::services::Certificates;

#[derive(Queueable)]
pub struct CheckCertificate {
    pub monitor: Monitor,
}

#[job]
impl CheckCertificate {
    async fn handle(self, certificates: Inject<Certificates>) -> laravel::Result<()> {
        let mut monitor = self.monitor;

        let Some(url) = monitor
            .url
            .clone()
            .filter(|url| monitor.check_ssl && url.starts_with("https://"))
        else {
            update!(monitor {
                ssl_expires_at: None,
                ssl_error: None,
                ssl_checked_at: Some(Timestamp::now()),
                ssl_reminded_days: None,
            })
            .await?;

            return Ok(());
        };

        let limit = std::time::Duration::from_secs(monitor.timeout_seconds.unsigned_abs().into());
        let (expires_at, error) = match certificates.expiry(&url, limit).await {
            Ok(expires_at) => (Some(expires_at), None),
            Err(error) => (None, Some(error)),
        };

        let reminded_days = match expires_at {
            Some(expires_at) => remind(&monitor, ExpiryKind::Ssl, expires_at, monitor.ssl_reminded_days).await?,
            None => monitor.ssl_reminded_days,
        };

        update!(monitor {
            ssl_expires_at: expires_at,
            ssl_error: error,
            ssl_checked_at: Some(Timestamp::now()),
            ssl_reminded_days: reminded_days,
        })
        .await?;

        Ok(())
    }
}
