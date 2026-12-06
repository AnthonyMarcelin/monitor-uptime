use std::time::{Duration, Instant};

use laravel::http::client::{Client, Error, reqwest};
use laravel::prelude::*;

use tokio::net::TcpStream;
use tokio::time::timeout;

use crate::models::Monitor;

pub struct CheckResult {
    pub up: bool,
    pub status_code: Option<i16>,
    pub latency_ms: Option<i32>,
    pub error: Option<String>,
}

impl CheckResult {
    pub fn passed() -> Self {
        Self {
            up: true,
            status_code: None,
            latency_ms: None,
            error: None,
        }
    }

    pub fn failed(error: String) -> Self {
        Self {
            up: false,
            status_code: None,
            latency_ms: None,
            error: Some(error),
        }
    }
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
    pub async fn check_port(&self, monitor: &Monitor) -> CheckResult {
        let (Some(host), Some(port)) = (monitor.host.as_deref(), monitor.port) else {
            return CheckResult::failed("The monitor has no host or port".to_string());
        };
        let Ok(port) = u16::try_from(port) else {
            return CheckResult::failed(format!("Invalid port {port}"));
        };

        let limit = Duration::from_secs(monitor.timeout_seconds.unsigned_abs().into());
        let started = Instant::now();

        match timeout(limit, TcpStream::connect((host, port))).await {
            Ok(Ok(_stream)) => CheckResult {
                latency_ms: Some(i32::try_from(started.elapsed().as_millis()).unwrap_or(i32::MAX)),
                ..CheckResult::passed()
            },
            Ok(Err(error)) => CheckResult::failed(format!("Could not connect to {host}:{port}: {error}")),
            Err(_elapsed) => CheckResult::failed(format!("Timed out after {} s", monitor.timeout_seconds)),
        }
    }

    pub async fn check(&self, monitor: &Monitor) -> CheckResult {
        let Some(url) = monitor.url.as_deref() else {
            return CheckResult::failed("The monitor has no URL".to_string());
        };

        let client = if monitor.follow_redirects {
            &self.following
        } else {
            &self.not_following
        };

        let started = Instant::now();
        let request = client.get(url).timeout(monitor.timeout_seconds.seconds());

        match request.await {
            Ok(response) => {
                let latency_ms = i32::try_from(started.elapsed().as_millis()).unwrap_or(i32::MAX);
                let code = response.status().as_u16() as i16;
                let error = failure(monitor, code, &response.text(), response.bytes().len());

                CheckResult {
                    up: error.is_none(),
                    status_code: Some(code),
                    latency_ms: Some(latency_ms),
                    error,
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

fn failure(monitor: &Monitor, code: i16, body: &str, body_bytes: usize) -> Option<String> {
    if !(monitor.status_code_min..=monitor.status_code_max).contains(&code) {
        return Some(format!(
            "Status {code} is outside {}-{}",
            monitor.status_code_min, monitor.status_code_max
        ));
    }

    if let Some(keyword) = &monitor.required_keyword
        && !body.contains(keyword.as_str())
    {
        return Some(format!("Keyword \"{keyword}\" not found"));
    }

    if let Some(keyword) = &monitor.forbidden_keyword
        && body.contains(keyword.as_str())
    {
        return Some(format!("Forbidden keyword \"{keyword}\" found"));
    }

    if let Some(min_bytes) = monitor.min_body_bytes
        && body_bytes < usize::try_from(min_bytes).unwrap_or(0)
    {
        return Some(format!("Body is {body_bytes} bytes, expected at least {min_bytes}"));
    }

    None
}
