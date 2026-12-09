use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::notification;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest, invalid};

use crate::config::services::Telegram;
use crate::http::toast::Toast;
use crate::models::{AlertContact, AlertKind, Monitor};
use crate::notifications::{TestAlert, split_topic_url};

#[laravel::input(fills = AlertContact)]
pub struct AlertContactForm {
    #[validate(required, max_length(255))]
    name: String,

    #[validate(required, label = "type")]
    kind: AlertKind,

    #[validate(required, max_length(2048), label = "destination")]
    target: String,

    #[serde(default)]
    enabled: bool,

    #[fill(skip)]
    #[serde(default)]
    alert_all_monitors: bool,
}

impl ValidatesRequest for AlertContactForm {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }

    async fn rules(&self, _request: &Request, rules: Rules) -> laravel::Result<Rules> {
        Ok(match self.kind {
            AlertKind::Email => rules.field("target", [Rule::email()]),
            AlertKind::Ntfy | AlertKind::Webhook => rules.field("target", [Rule::url(["http", "https"])]),
            AlertKind::Slack | AlertKind::Discord => rules.field("target", [Rule::url(["https"])]),
            AlertKind::Telegram => rules,
        })
    }
}

impl AlertContactForm {
    fn check_target(&self) -> laravel::Result<()> {
        let target = self.target.as_str();

        match self.kind {
            AlertKind::Ntfy if split_topic_url(target).is_none() => {
                invalid!(target => "The destination must end with a topic, like https://ntfy.sh/my-topic.");
            }
            AlertKind::Slack if !target.starts_with("https://hooks.slack.com/") => {
                invalid!(target => "Paste a Slack incoming webhook URL, starting with https://hooks.slack.com/.");
            }
            AlertKind::Discord
                if !target.starts_with("https://discord.com/api/webhooks/")
                    && !target.starts_with("https://discordapp.com/api/webhooks/") =>
            {
                invalid!(target => "Paste a Discord webhook URL, starting with https://discord.com/api/webhooks/.");
            }
            AlertKind::Telegram if !is_telegram_chat(target) => {
                invalid!(target => "Enter a chat ID like 123456789 or -1001234567890, or a channel like @my_channel.");
            }
            _ => {}
        }

        Ok(())
    }

    fn webhook_secret(&self, current: Option<String>) -> Option<String> {
        (self.kind == AlertKind::Webhook).then(|| current.unwrap_or_else(|| laravel::str::random(40)))
    }
}

fn telegram_ready() -> bool {
    laravel::config().section::<Telegram>().token().is_some()
}

fn is_telegram_chat(target: &str) -> bool {
    match target.strip_prefix('@') {
        Some(name) => name.len() >= 5 && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'),
        None => {
            let digits = target.strip_prefix('-').unwrap_or(target);
            !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())
        }
    }
}

pub async fn index() -> laravel::Result<Page> {
    let contacts = AlertContact::query().order_by(AlertContact::name).get().await?;

    Ok(inertia::render("alert-contacts/Index", props! { contacts }))
}

pub async fn create() -> Page {
    inertia::render("alert-contacts/Create", props! { telegram_ready => telegram_ready() })
}

pub async fn store(Valid(form): Valid<AlertContactForm>) -> laravel::Result<Redirect> {
    form.check_target()?;
    let contact = create!(AlertContact {
        secret: form.webhook_secret(None),
        ..&form
    })
    .await?;

    if form.alert_all_monitors {
        let monitors = Monitor::all().await?;
        contact.monitors().attach(&monitors).await?;
    }

    Ok(redirect!(index))
}

pub async fn edit(alert_contact: AlertContact) -> Page {
    let secret = alert_contact.secret.clone();

    inertia::render(
        "alert-contacts/Edit",
        props! { contact => alert_contact, secret, telegram_ready => telegram_ready() },
    )
}

pub async fn update(
    mut alert_contact: AlertContact,
    Valid(form): Valid<AlertContactForm>,
) -> laravel::Result<Redirect> {
    form.check_target()?;
    let secret = form.webhook_secret(alert_contact.secret.clone());
    update!(alert_contact { secret: secret, ..form }).await?;

    Ok(redirect!(index))
}

pub async fn destroy(alert_contact: AlertContact) -> laravel::Result<Redirect> {
    alert_contact.delete().await?;

    Ok(redirect!(index))
}

pub async fn send_test(alert_contact: AlertContact) -> laravel::Result<Redirect> {
    let toast = match notification::to(&alert_contact).send(TestAlert).await {
        Ok(()) => Toast {
            kind: "success",
            message: format!("Test alert sent to {}.", alert_contact.name),
        },
        Err(error) => Toast {
            kind: "error",
            message: format!("Could not reach {}: {error}", alert_contact.name),
        },
    };
    inertia::flash("toast", toast)?;

    Ok(Redirect::back())
}
