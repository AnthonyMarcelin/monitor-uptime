use laravel::slack::{Button, Message};

use crate::notifications::{HookMessage, WebhookPayload};

const DISCORD_LIMIT: usize = 2000;
const TELEGRAM_LIMIT: usize = 4096;

pub struct AlertText {
    emoji: &'static str,
    title: String,
    body: String,
    link: Option<String>,
}

impl AlertText {
    pub fn new(emoji: &'static str, title: String, body: &str, link: Option<&str>) -> Self {
        Self {
            emoji,
            title,
            body: body.to_string(),
            link: link.map(str::to_string),
        }
    }

    pub fn slack(&self) -> Message {
        let message = Message::new(format!("{} {}: {}", self.emoji, self.title, self.body))
            .header(format!("{} {}", self.emoji, self.title))
            .section(self.body.as_str());

        match &self.link {
            Some(link) => message.actions([Button::link("View monitor", link.as_str())]),
            None => message,
        }
    }

    pub fn hook(&self, webhook: WebhookPayload) -> HookMessage {
        HookMessage {
            discord: self.discord(),
            telegram: self.telegram(),
            webhook,
        }
    }

    fn discord(&self) -> String {
        let content = format!(
            "{} **{}**\n{}",
            self.emoji,
            escape_discord(&self.title),
            escape_discord(&self.body)
        );

        self.fit(content, |link| format!("\n<{link}>"), DISCORD_LIMIT)
    }

    fn telegram(&self) -> String {
        let content = format!("{} {}\n{}", self.emoji, self.title, self.body);

        self.fit(content, |link| format!("\n{link}"), TELEGRAM_LIMIT)
    }

    fn fit(&self, content: String, link: impl Fn(&str) -> String, limit: usize) -> String {
        let link = self.link.as_deref().map(link).unwrap_or_default();
        let room = limit.saturating_sub(link.chars().count());

        content.chars().take(room).chain(link.chars()).collect()
    }
}

fn escape_discord(text: &str) -> String {
    text.chars()
        .flat_map(|c| match c {
            '\\' | '*' | '_' | '~' | '`' | '|' | '>' => vec!['\\', c],
            _ => vec![c],
        })
        .collect()
}
