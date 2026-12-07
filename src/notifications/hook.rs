use laravel::http::client;
use laravel::notification;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::config::services::Telegram;

#[derive(Clone, Copy)]
pub struct Hook;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HookRoute {
    Discord(String),
    Telegram(String),
    Webhook(String),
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
        }
    }
}

#[notification::channel(name = "hook")]
impl Hook {
    async fn send(route: HookRoute, message: HookMessage) -> laravel::Result<()> {
        let request = match route {
            HookRoute::Discord(url) => client::post(url).json(json!({ "content": message.discord })),
            HookRoute::Webhook(url) => client::post(url).json(&message.webhook),
            HookRoute::Telegram(chat_id) => {
                let token = laravel::config()
                    .section::<Telegram>()
                    .bot_token
                    .clone()
                    .filter(|token| !token.is_empty())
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
