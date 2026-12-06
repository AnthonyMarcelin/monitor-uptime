use std::time::Instant;

use laravel::http::client::{Client, Error, reqwest};
use laravel::prelude::*;

use crate::models::Monitor;

pub struct CheckResult {
    pub up: bool,
    pub status_code: Option<i16>,
    pub latency_ms: Option<i32>,
    pub error: Option<String>,
}

pub struct Checker {
    following: Client,
    not_following: Client,
}

impl Default for Checker {
    fn default() -> Self {
        Self {
            following: Client::new().user_agent("monitor-uptime"),
            not_following: Client::new()
                .user_agent("monitor-uptime")
                .configure_transport(|transport| transport.redirect(reqwest::redirect::Policy::none())),
        }
    }
}

impl Checker {
    pub async fn check(&self, monitor: &Monitor) -> CheckResult {
        let client = if monitor.follow_redirects {
            &self.following
        } else {
            &self.not_following
        };

        let started = Instant::now();
        let request = client.get(&monitor.url).timeout(monitor.timeout_seconds.seconds());

        match request.await {
            Ok(response) => {
                let code = response.status().as_u16() as i16;

                CheckResult {
                    up: (monitor.status_code_min..=monitor.status_code_max).contains(&code),
                    status_code: Some(code),
                    latency_ms: Some(i32::try_from(started.elapsed().as_millis()).unwrap_or(i32::MAX)),
                    error: None,
                }
            }
            Err(Error::Connection(error)) if error.is_timeout() => CheckResult {
                up: false,
                status_code: None,
                latency_ms: None,
                error: Some(format!("Timed out after {} s", monitor.timeout_seconds)),
            },
            Err(error) => CheckResult {
                up: false,
                status_code: None,
                latency_ms: None,
                error: Some(error.to_string()),
            },
        }
    }
}
