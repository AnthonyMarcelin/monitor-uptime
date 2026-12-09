use laravel::model::update;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;

use crate::models::Monitor;
use crate::notifications::{ExpiryKind, remind};
use crate::services::{DomainExpiry, domain_expiry};

#[derive(Queueable)]
pub struct CheckDomain {
    pub monitor: Monitor,
}

#[job]
impl CheckDomain {
    async fn handle(self) -> laravel::Result<()> {
        let mut monitor = self.monitor;

        let (expires_at, error) = match monitor.url.as_deref().filter(|_| monitor.check_domain) {
            Some(url) => match domain_expiry(url).await {
                Ok(DomainExpiry::Expires(expires_at)) => (Some(expires_at), None),
                Ok(DomainExpiry::NotApplicable) => (None, None),
                Err(error) => (None, Some(error)),
            },
            None => (None, None),
        };

        let reminded_days = match (expires_at, &error) {
            (Some(expires_at), _) => {
                remind(&monitor, ExpiryKind::Domain, expires_at, monitor.domain_reminded_days).await?
            }
            (None, Some(_)) => monitor.domain_reminded_days,
            (None, None) => None,
        };

        update!(monitor {
            domain_expires_at: expires_at,
            domain_error: error,
            domain_checked_at: Some(Timestamp::now()),
            domain_reminded_days: reminded_days,
        })
        .await?;

        Ok(())
    }
}
