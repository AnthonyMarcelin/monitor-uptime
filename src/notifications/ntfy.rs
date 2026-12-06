use laravel::http::client;
use laravel::notification;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy)]
pub struct Ntfy;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtfyMessage {
    pub title: String,
    pub message: String,
    pub priority: u8,
    pub tags: Vec<String>,
    pub click: Option<String>,
}

#[derive(Serialize)]
struct Publish<'a> {
    topic: &'a str,
    #[serde(flatten)]
    message: &'a NtfyMessage,
}

#[notification::channel(name = "ntfy")]
impl Ntfy {
    async fn send(topic_url: String, message: NtfyMessage) -> laravel::Result<()> {
        let (server, topic) = split_topic_url(&topic_url)
            .ok_or_else(|| laravel::abort_with(500, format!("{topic_url} is not an ntfy topic URL")))?;

        client::post(server)
            .json(Publish {
                topic,
                message: &message,
            })
            .ensure_successful()
            .await?;

        Ok(())
    }
}

pub fn split_topic_url(url: &str) -> Option<(&str, &str)> {
    let url = url.trim_end_matches('/');
    let (server, topic) = url.rsplit_once('/')?;

    if topic.is_empty() || !server.contains("://") || server.ends_with('/') {
        return None;
    }

    Some((server, topic))
}
