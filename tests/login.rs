use app::models::User;
use laravel::model::create;
use laravel::rate_limit::TooManyAttempts;
use laravel::testing::prelude::*;

async fn create_account() -> laravel::Result<User> {
    create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await
}

#[laravel::test]
async fn guests_see_the_login_page(app: Application) -> laravel::Result<()> {
    app.get("/login").await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn the_account_can_log_in(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.post("/login")
        .form([("email", "anthony@example.com"), ("password", "correct-horse")])
        .await
        .assert_redirect_to("/monitors")
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn the_email_is_not_case_sensitive(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.post("/login")
        .form([("email", "Anthony@Example.com"), ("password", "correct-horse")])
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn a_wrong_password_is_rejected(app: Application) -> laravel::Result<()> {
    create_account().await?;

    app.post("/login")
        .from("/login")
        .form([("email", "anthony@example.com"), ("password", "wrong-password")])
        .await
        .assert_redirect_back_with_errors(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn login_is_blocked_after_five_failures(app: Application) -> laravel::Result<()> {
    create_account().await?;

    for _ in 0..5 {
        app.post("/login")
            .from("/login")
            .form([("email", "anthony@example.com"), ("password", "wrong-password")])
            .await
            .assert_redirect_back_with_errors(&["email"]);
    }

    app.post("/login")
        .form([("email", "anthony@example.com"), ("password", "correct-horse")])
        .await
        .assert_too_many_requests()
        .assert_error::<TooManyAttempts>()
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn the_block_lifts_after_a_minute(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    for _ in 0..5 {
        app.post("/login")
            .form([("email", "anthony@example.com"), ("password", "wrong-password")])
            .await;
    }

    app.travel(2.minutes());

    app.post("/login")
        .form([("email", "anthony@example.com"), ("password", "correct-horse")])
        .await
        .assert_authenticated_as(&user);

    Ok(())
}

#[laravel::test]
async fn a_logged_in_user_is_sent_away_from_the_login_page(app: Application) -> laravel::Result<()> {
    let user = create_account().await?;

    app.get("/login").acting_as(&user).await.assert_redirect_to("/monitors");

    Ok(())
}
