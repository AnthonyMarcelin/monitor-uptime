use laravel::model::update;
use laravel::queue::{Queueable, job};
use laravel::time::Timestamp;

use crate::models::Monitor;
use crate::services::{DomainExpiry, domain_expiry};

#[derive(Queueable)]
pub struct CheckDomain {
    pub monitor: Monitor,
}

#[job]
impl CheckDomain {
    async fn handle(self) -> laravel::Result<()> {
        let mut monitor = self.monitor;

        let (expires_at, error) = if monitor.check_domain {
            match domain_expiry(&monitor.url).await {
                Ok(DomainExpiry::Expires(expires_at)) => (Some(expires_at), None),
                Ok(DomainExpiry::NotApplicable) => (None, None),
                Err(error) => (None, Some(error)),
            }
        } else {
            (None, None)
        };

        update!(monitor {
            domain_expires_at: expires_at,
            domain_error: error,
            domain_checked_at: Some(Timestamp::now()),
        })
        .await?;

        Ok(())
    }
}
