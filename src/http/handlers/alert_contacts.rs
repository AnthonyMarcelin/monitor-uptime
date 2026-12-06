use laravel::inertia::{self, Page, props};
use laravel::model::{create, update};
use laravel::notification;
use laravel::prelude::*;
use laravel::validation::{Rule, Rules, ValidatesRequest, invalid};
use serde::Serialize;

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
            AlertKind::Ntfy => rules.field("target", [Rule::url(["http", "https"])]),
        })
    }
}

impl AlertContactForm {
    fn check_topic(&self) -> laravel::Result<()> {
        if self.kind == AlertKind::Ntfy && split_topic_url(&self.target).is_none() {
            invalid!(target => "The destination must end with a topic, like https://ntfy.sh/my-topic.");
        }

        Ok(())
    }
}

pub async fn index() -> laravel::Result<Page> {
    let contacts = AlertContact::query().order_by(AlertContact::name).get().await?;

    Ok(inertia::render("alert-contacts/Index", props! { contacts }))
}

pub async fn create() -> Page {
    inertia::render("alert-contacts/Create", props! {})
}

pub async fn store(Valid(form): Valid<AlertContactForm>) -> laravel::Result<Redirect> {
    form.check_topic()?;
    let contact = create!(AlertContact { ..&form }).await?;

    if form.alert_all_monitors {
        let monitors = Monitor::all().await?;
        contact.monitors().attach(&monitors).await?;
    }

    Ok(redirect!(index))
}

pub async fn edit(alert_contact: AlertContact) -> Page {
    inertia::render("alert-contacts/Edit", props! { contact => alert_contact })
}

pub async fn update(
    mut alert_contact: AlertContact,
    Valid(form): Valid<AlertContactForm>,
) -> laravel::Result<Redirect> {
    form.check_topic()?;
    update!(alert_contact { ..form }).await?;

    Ok(redirect!(index))
}

pub async fn destroy(alert_contact: AlertContact) -> laravel::Result<Redirect> {
    alert_contact.delete().await?;

    Ok(redirect!(index))
}

#[derive(Serialize)]
struct Toast {
    kind: &'static str,
    message: String,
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
