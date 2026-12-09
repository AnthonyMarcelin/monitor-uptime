use app::mail::TestAlertEmail;
use app::mail::brevo::ENDPOINT;
use laravel::http::client;
use laravel::mail;
use laravel::testing::prelude::*;
use serde_json::json;

fn with_brevo() -> Application {
    app::testing::configure()
        .with_env("MAIL_MAILER", "brevo")
        .with_env("BREVO_API_KEY", "xkeysib-test")
        .with_env("MAIL_FROM_ADDRESS", "contact@forgedigitalesolutions.com")
        .with_env("MAIL_FROM_NAME", "monitor-uptime")
        .create()
}

fn test_alert() -> TestAlertEmail {
    TestAlertEmail {
        contact_name: "Anthony".to_string(),
    }
}

#[laravel::test(app = with_brevo)]
async fn emails_go_out_through_the_brevo_api() -> laravel::Result<()> {
    let http = client::fake().with(
        ENDPOINT,
        client::response()
            .status(201)
            .json(json!({ "messageId": "<abc@smtp-relay.brevo.com>" })),
    );

    mail::to("anthony@example.com").send(test_alert()).await?;

    let sent = http.sent();
    assert_eq!(sent.len(), 1);
    let request = &sent[0];
    let data = request.data();
    assert_eq!(request.header("api-key"), Some("xkeysib-test"));
    assert_eq!(
        data["sender"],
        json!({ "email": "contact@forgedigitalesolutions.com", "name": "monitor-uptime" })
    );
    assert_eq!(data["to"], json!([{ "email": "anthony@example.com" }]));
    assert_eq!(data["subject"], "Test alert from monitor-uptime");
    assert!(
        data["htmlContent"]
            .as_str()
            .is_some_and(|html| html.contains("Anthony"))
    );

    Ok(())
}

#[laravel::test(app = with_brevo)]
async fn a_rejected_email_is_an_error() -> laravel::Result<()> {
    let _http = client::fake().with(
        ENDPOINT,
        client::response()
            .status(401)
            .json(json!({ "code": "unauthorized", "message": "Key not found" })),
    );

    let result = mail::to("anthony@example.com").send(test_alert()).await;

    assert!(result.is_err());

    Ok(())
}
