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
