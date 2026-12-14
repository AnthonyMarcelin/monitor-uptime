use std::collections::BTreeSet;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::{Duration, Instant};

use hickory_resolver::TokioResolver;
use hickory_resolver::proto::rr::RecordType;
use laravel::http::client::{Client, Error, reqwest};
use laravel::prelude::*;

use surge_ping::{Client as PingClient, Config as PingConfig, ICMP, PingIdentifier, PingSequence, SurgeError};
use tokio::net::{TcpStream, lookup_host};
use tokio::time::timeout;

use crate::models::{DnsRecordType, Monitor};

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
    resolver: Result<TokioResolver, String>,
}

impl Default for Checker {
    fn default() -> Self {
        Self {
            following: Client::new().user_agent("monitor-uptime"),
            not_following: Client::new()
                .user_agent("monitor-uptime")
                .configure_transport(|transport| transport.redirect(reqwest::redirect::Policy::none())),
            resolver: TokioResolver::builder_tokio()
                .and_then(|builder| builder.build())
                .map_err(|error| error.to_string()),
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

    pub async fn check_ping(&self, monitor: &Monitor) -> CheckResult {
        let Some(host) = monitor.host.as_deref() else {
            return CheckResult::failed("The monitor has no host".to_string());
        };

        let address = match lookup_host((host, 0)).await.map(|mut addresses| addresses.next()) {
            Ok(Some(address)) => address,
            Ok(None) => return CheckResult::failed(format!("{host} has no address")),
            Err(error) => return CheckResult::failed(format!("Could not resolve {host}: {error}")),
        };

        let config = match address {
            SocketAddr::V4(_) => PingConfig::default(),
            SocketAddr::V6(_) => PingConfig::builder().kind(ICMP::V6).build(),
        };
        let client = match PingClient::new(&config) {
            Ok(client) => client,
            Err(error) => return CheckResult::failed(format!("Could not open an ICMP socket: {error}")),
        };

        let mut pinger = client.pinger(address.ip(), next_ping_identifier()).await;
        pinger.timeout(Duration::from_secs(monitor.timeout_seconds.unsigned_abs().into()));

        match pinger.ping(PingSequence(0), &[0; 56]).await {
            Ok((_reply, round_trip)) => CheckResult {
                latency_ms: Some(i32::try_from(round_trip.as_millis()).unwrap_or(i32::MAX)),
                ..CheckResult::passed()
            },
            Err(SurgeError::Timeout { .. }) => {
                CheckResult::failed(format!("No reply from {host} within {} s", monitor.timeout_seconds))
            }
            Err(error) => CheckResult::failed(format!("Could not ping {host}: {error}")),
        }
    }

    pub async fn check_dns(&self, monitor: &Monitor) -> CheckResult {
        let (Some(host), Some(record_type)) = (monitor.host.as_deref(), monitor.dns_record_type) else {
            return CheckResult::failed("The monitor has no host or record type".to_string());
        };
        let resolver = match &self.resolver {
            Ok(resolver) => resolver,
            Err(error) => return CheckResult::failed(format!("Could not read the DNS configuration: {error}")),
        };

        let wanted = dns_query_type(record_type);
        let limit = Duration::from_secs(monitor.timeout_seconds.unsigned_abs().into());
        let started = Instant::now();

        let lookup = match timeout(limit, resolver.lookup(format!("{host}."), wanted)).await {
            Ok(Ok(lookup)) => lookup,
            Ok(Err(error)) if error.is_nx_domain() => {
                return CheckResult::failed(format!("{host} does not exist"));
            }
            Ok(Err(error)) if error.is_no_records_found() => {
                return CheckResult::failed(format!("{host} has no {wanted} record"));
            }
            Ok(Err(error)) => return CheckResult::failed(format!("Could not resolve {host}: {error}")),
            Err(_elapsed) => return CheckResult::failed(format!("Timed out after {} s", monitor.timeout_seconds)),
        };
        let latency_ms = Some(i32::try_from(started.elapsed().as_millis()).unwrap_or(i32::MAX));

        let found: BTreeSet<String> = lookup
            .answers()
            .iter()
            .filter(|record| record.record_type() == wanted)
            .map(|record| normalize_dns_value(record_type, &record.data.to_string()))
            .collect();
        let expected: BTreeSet<String> = monitor
            .dns_expected
            .as_deref()
            .unwrap_or_default()
            .lines()
            .map(|value| normalize_dns_value(record_type, value))
            .filter(|value| !value.is_empty())
            .collect();

        let error = if found.is_empty() {
            Some(format!("{host} has no {wanted} record"))
        } else if !expected.is_empty() && expected != found {
            Some(format!("Expected {}, got {}", join(&expected), join(&found)))
        } else {
            None
        };

        CheckResult {
            up: error.is_none(),
            latency_ms,
            error,
            ..CheckResult::passed()
        }
    }

    /// Fetches a page the way HTTP checks do. Returns its status and body, or `None` when the
    /// request fails.
    pub async fn fetch(&self, url: &str, follow_redirects: bool, timeout_seconds: i32) -> Option<(i16, String)> {
        let client = if follow_redirects {
            &self.following
        } else {
            &self.not_following
        };
        let response = client.get(url).timeout(timeout_seconds.seconds()).await.ok()?;

        Some((response.status().as_u16() as i16, response.text().into_owned()))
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

pub fn contains_ignoring_case(body: &str, keyword: &str) -> bool {
    body.to_lowercase().contains(&keyword.to_lowercase())
}

fn failure(monitor: &Monitor, code: i16, body: &str, body_bytes: usize) -> Option<String> {
    if !(monitor.status_code_min..=monitor.status_code_max).contains(&code) {
        return Some(format!(
            "Status {code} is outside {}-{}",
            monitor.status_code_min, monitor.status_code_max
        ));
    }

    if let Some(keyword) = &monitor.required_keyword
        && !contains_ignoring_case(body, keyword)
    {
        return Some(format!("Keyword \"{keyword}\" not found"));
    }

    if let Some(keyword) = &monitor.forbidden_keyword
        && contains_ignoring_case(body, keyword)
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

fn next_ping_identifier() -> PingIdentifier {
    static NEXT: AtomicU16 = AtomicU16::new(1);

    PingIdentifier(NEXT.fetch_add(1, Ordering::Relaxed))
}

fn dns_query_type(record_type: DnsRecordType) -> RecordType {
    match record_type {
        DnsRecordType::A => RecordType::A,
        DnsRecordType::Aaaa => RecordType::AAAA,
        DnsRecordType::Cname => RecordType::CNAME,
        DnsRecordType::Mx => RecordType::MX,
        DnsRecordType::Ns => RecordType::NS,
        DnsRecordType::Txt => RecordType::TXT,
    }
}

fn normalize_dns_value(record_type: DnsRecordType, value: &str) -> String {
    let value = value.trim().trim_end_matches('.');

    match record_type {
        DnsRecordType::Txt => value.to_string(),
        DnsRecordType::A | DnsRecordType::Aaaa | DnsRecordType::Cname | DnsRecordType::Mx | DnsRecordType::Ns => {
            value.to_lowercase()
        }
    }
}

fn join(values: &BTreeSet<String>) -> String {
    values.iter().map(String::as_str).collect::<Vec<_>>().join(", ")
}
