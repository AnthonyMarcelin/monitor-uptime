use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_are_sent_to_the_login_page(app: Application) {
    app.get("/").await.assert_redirect_to("/login").assert_guest();
}

#[laravel::test]
async fn the_logged_in_user_sees_the_home_page(app: Application) -> laravel::Result<()> {
    let user = create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await?;

    app.get("/").acting_as(&user).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn the_user_returns_to_the_page_asked_for_after_logging_in(app: Application) -> laravel::Result<()> {
    let user = create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await?;

    // A guest asks for a protected page: Authenticate remembers it in the session.
    let visit = app.get("/").await;

    app.post("/login")
        .with_cookies_from(&visit)
        .form([("email", "anthony@example.com"), ("password", "correct-horse")])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&user);

    Ok(())
}
