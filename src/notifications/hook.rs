use hmac::{Hmac, KeyInit, Mac};
use laravel::http::client;
use laravel::notification;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::Sha256;

use crate::config::services::Telegram;
use crate::models::Check;

pub const SIGNATURE_HEADER: &str = "x-monitor-uptime-signature";

#[derive(Clone, Copy)]
pub struct Hook;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HookRoute {
    Discord(String),
    Telegram(String),
    Webhook { url: String, secret: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HookMessage {
    pub discord: String,
    pub telegram: String,
    pub webhook: WebhookPayload,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebhookEvent {
    Down,
    Up,
    Test,
    SslExpiry,
    DomainExpiry,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WebhookMonitor {
    pub name: String,
    pub url: String,
    pub link: String,
}

impl WebhookMonitor {
    pub fn new(name: &str, url: &str, link: &str) -> Self {
        Self {
            name: name.to_string(),
            url: url.to_string(),
            link: link.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WebhookPayload {
    pub event: WebhookEvent,
    pub message: String,
    pub monitor: Option<WebhookMonitor>,
    pub cause: Option<String>,
    pub started_at: Option<Timestamp>,
    pub downtime_seconds: Option<i64>,
    pub expires_at: Option<Timestamp>,
    pub agent: Option<AgentContext>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentContext {
    pub incident_id: Option<u64>,
    pub monitor_id: u64,
    pub repository: Option<String>,
    pub agent_notes: Option<String>,
    pub api_url: String,
    pub failed_check: Option<WebhookCheck>,
    pub recent_checks: Vec<WebhookCheck>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WebhookCheck {
    pub checked_at: Timestamp,
    pub up: bool,
    pub status_code: Option<i16>,
    pub latency_ms: Option<i32>,
    pub error: Option<String>,
}

impl From<&Check> for WebhookCheck {
    fn from(check: &Check) -> Self {
        Self {
            checked_at: check.checked_at,
            up: check.up,
            status_code: check.status_code,
            latency_ms: check.latency_ms,
            error: check.error.clone(),
        }
    }
}

impl WebhookPayload {
    pub fn new(event: WebhookEvent, message: impl Into<String>) -> Self {
        Self {
            event,
            message: message.into(),
            monitor: None,
            cause: None,
            started_at: None,
            downtime_seconds: None,
            expires_at: None,
            agent: None,
        }
    }
}

#[notification::channel(name = "hook")]
impl Hook {
    async fn send(route: HookRoute, message: HookMessage) -> laravel::Result<()> {
        let request = match route {
            HookRoute::Discord(url) => client::post(url).json(json!({ "content": message.discord })),
            HookRoute::Webhook { url, secret } => {
                let body = serde_json::to_vec(&message.webhook)?;
                let request = match secret {
                    Some(secret) => client::post(url).header(SIGNATURE_HEADER, signature(&secret, &body)),
                    None => client::post(url),
                };
                request.body(body, "application/json")
            }
            HookRoute::Telegram(chat_id) => {
                let config = laravel::config();
                let token = config
                    .section::<Telegram>()
                    .token()
                    .ok_or_else(|| laravel::abort_with(500, "TELEGRAM_BOT_TOKEN is not set"))?;
                client::post(format!("https://api.telegram.org/bot{token}/sendMessage")).json(json!({
                    "chat_id": chat_id,
                    "text": message.telegram,
                    "disable_web_page_preview": true,
                }))
            }
        };

        request.ensure_successful().await?;

        Ok(())
    }
}

fn signature(secret: &str, body: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("HMAC accepts keys of any length");
    mac.update(body);

    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}
