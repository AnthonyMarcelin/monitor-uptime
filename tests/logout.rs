use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_user_is_logged_out_and_sent_to_the_login_page(app: Application) -> laravel::Result<()> {
    let user = create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await?;

    app.post("/logout")
        .acting_as(&user)
        .await
        .assert_redirect_to("/login")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn the_session_no_longer_works_after_logout(app: Application) -> laravel::Result<()> {
    create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await?;

    let login = app
        .post("/login")
        .form([("email", "anthony@example.com"), ("password", "correct-horse")])
        .await;

    let logout = app.post("/logout").with_cookies_from(&login).await;

    logout.assert_guest();

    // Logged in, /login would redirect to the home page. Logged out, it shows the form.
    app.get("/login").with_cookies_from(&logout).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn guests_cannot_log_out(app: Application) {
    app.post("/logout").await.assert_redirect_to("/login").assert_guest();
}
