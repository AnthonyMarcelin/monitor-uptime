use laravel::http::client;
use laravel::mail::{Address, Email, SentMessage, Transport};
use serde::Deserialize;
use serde_json::{Value, json};

pub const ENDPOINT: &str = "https://api.brevo.com/v3/smtp/email";

pub struct BrevoTransport {
    pub api_key: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Accepted {
    message_id: String,
}

impl Transport for BrevoTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let accepted: Accepted = client::post(ENDPOINT)
            .header("api-key", &self.api_key)
            .json(payload(email))
            .ensure_successful()
            .await?
            .json()?;

        Ok(SentMessage::new(accepted.message_id))
    }
}

fn payload(email: &Email) -> Value {
    let mut body = json!({
        "sender": contact(email.from()),
        "to": email.to().iter().map(contact).collect::<Vec<_>>(),
        "subject": email.subject(),
    });

    for (field, list) in [("cc", email.cc()), ("bcc", email.bcc())] {
        if !list.is_empty() {
            body[field] = list.iter().map(contact).collect();
        }
    }
    if let Some(reply_to) = email.reply_to().first() {
        body["replyTo"] = contact(reply_to);
    }
    match (email.html(), email.text()) {
        (Some(html), _) => body["htmlContent"] = html.into(),
        (None, Some(text)) => body["textContent"] = text.into(),
        (None, None) => {}
    }

    body
}

fn contact(address: &Address) -> Value {
    match address.name() {
        Some(name) => json!({ "email": address.email(), "name": name }),
        None => json!({ "email": address.email() }),
    }
}
