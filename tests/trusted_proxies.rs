use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn redirects_keep_https_behind_the_dokploy_proxy(app: Application) -> laravel::Result<()> {
    let response = app
        .get("/monitors")
        .with_ip([10, 0, 1, 15])
        .header("x-forwarded-proto", "https")
        .await;

    response.assert_redirect();
    assert!(
        response
            .header("location")
            .is_some_and(|location| location.starts_with("https://"))
    );

    Ok(())
}

#[laravel::test]
async fn other_callers_cannot_claim_https(app: Application) -> laravel::Result<()> {
    let response = app
        .get("/monitors")
        .with_ip([203, 0, 113, 7])
        .header("x-forwarded-proto", "https")
        .await;

    response.assert_redirect();
    assert!(
        response
            .header("location")
            .is_some_and(|location| location.starts_with("http://"))
    );

    Ok(())
}

#[laravel::test]
async fn login_throttling_counts_each_client_behind_the_proxy(app: Application) -> laravel::Result<()> {
    create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await?;

    for _ in 0..5 {
        app.post("/login")
            .with_ip([10, 0, 1, 15])
            .header("x-forwarded-for", "203.0.113.7")
            .form([("email", "anthony@example.com"), ("password", "wrong")])
            .await;
    }

    app.post("/login")
        .with_ip([10, 0, 1, 15])
        .header("x-forwarded-for", "198.51.100.4")
        .form([("email", "anthony@example.com"), ("password", "correct-horse")])
        .await
        .assert_redirect_to("/monitors");

    Ok(())
}

fn behind_a_public_proxy() -> Application {
    app::testing::configure()
        .with_env("TRUSTED_PROXIES", "203.0.113.0/24, 198.51.100.4")
        .create()
}

fn with_invalid_proxies() -> Application {
    app::testing::configure()
        .with_env("TRUSTED_PROXIES", "not-a-network")
        .create()
}

async fn redirect_location(app: &Application, ip: [u8; 4]) -> String {
    let response = app
        .get("/monitors")
        .with_ip(ip)
        .header("x-forwarded-proto", "https")
        .await;

    response.assert_redirect();
    response.header("location").unwrap_or_default().to_string()
}

#[laravel::test]
async fn private_networks_are_trusted_by_default(app: Application) -> laravel::Result<()> {
    assert!(redirect_location(&app, [172, 18, 0, 3]).await.starts_with("https://"));
    assert!(redirect_location(&app, [192, 168, 1, 10]).await.starts_with("https://"));

    Ok(())
}

#[laravel::test(app = behind_a_public_proxy)]
async fn trusted_proxies_come_from_the_environment(app: Application) -> laravel::Result<()> {
    assert!(redirect_location(&app, [203, 0, 113, 7]).await.starts_with("https://"));
    assert!(redirect_location(&app, [198, 51, 100, 4]).await.starts_with("https://"));
    assert!(redirect_location(&app, [10, 0, 1, 15]).await.starts_with("http://"));

    Ok(())
}

#[laravel::test(app = with_invalid_proxies)]
async fn an_invalid_list_trusts_no_proxy(app: Application) -> laravel::Result<()> {
    assert!(redirect_location(&app, [10, 0, 1, 15]).await.starts_with("http://"));

    Ok(())
}
