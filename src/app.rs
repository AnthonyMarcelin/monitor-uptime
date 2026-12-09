use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::{Application, inertia, model};

use crate::config::services::Brevo;
use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::mail::brevo::BrevoTransport;
use crate::models::User;
use crate::routes;
use crate::services::{Certificates, Checker};

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_config(|config, _| {
            config.mail.add_mailer("brevo", MailerConfig::custom("brevo"));
        })
        .with_services(|app| {
            app.instance(Checker::default());
            app.instance(Certificates::default());
            app.mail().extend("brevo", async |app, _mailer| {
                let api_key = app.config().section::<Brevo>().api_key.clone().unwrap_or_default();

                Ok(BrevoTransport { api_key })
            });
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.trust_proxies(["10.0.1.0/24"]);
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
}

pub fn create() -> Application {
    configure().create()
}
