use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_root_url_leads_to_the_monitors(app: Application) {
    app.get("/").await.assert_redirect_to("/monitors");
}

#[laravel::test]
async fn the_user_returns_to_the_page_asked_for_after_logging_in(app: Application) -> laravel::Result<()> {
    let user = create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "correct-horse",
    })
    .await?;

    let visit = app.get("/monitors/create").await;
    visit.assert_redirect_to("/login");

    app.post("/login")
        .with_cookies_from(&visit)
        .form([("email", "anthony@example.com"), ("password", "correct-horse")])
        .await
        .assert_redirect_to("/monitors/create")
        .assert_authenticated_as(&user);

    Ok(())
}
