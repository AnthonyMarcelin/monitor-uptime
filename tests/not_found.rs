use laravel::testing::prelude::*;

#[laravel::test]
async fn an_unknown_url_returns_404(app: Application) {
    app.get("/does-not-exist").await.assert_not_found();
}

#[laravel::test]
async fn an_unknown_url_sets_no_cookie(app: Application) {
    app.get("/favicon.ico")
        .await
        .assert_not_found()
        .assert_header_missing("set-cookie");
}

#[laravel::test]
async fn a_regular_page_still_starts_a_session(app: Application) {
    app.get("/login").await.assert_header_present("set-cookie");
}
