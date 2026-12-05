use app::models::User;
use laravel::hash;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn it_creates_the_account_when_none_exists(app: Application) -> laravel::Result<()> {
    app.command("user:create")
        .expects_question("Name", "Anthony")
        .expects_question("Email address", "anthony@example.com")
        .expects_password("Password", "correct-horse")
        .await
        .assert_successful()
        .assert_error_output_contains("Account created.");

    let user = User::query().first().await?.expect("the account was created");

    assert_eq!(user.name, "Anthony");
    assert_eq!(user.email, "anthony@example.com");
    assert!(hash::check("correct-horse", &user.password).await);

    Ok(())
}

#[laravel::test]
async fn it_resets_the_password_of_the_existing_account(app: Application) -> laravel::Result<()> {
    create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "old-password",
    })
    .await?;

    app.command("user:create")
        .expects_confirmation("Reset its password?", true)
        .expects_password("New password", "new-password")
        .await
        .assert_successful()
        .assert_error_output_contains("Password reset.");

    let users = User::query().count().await?;
    let user = User::query().first().await?.expect("the account still exists");

    assert_eq!(users, 1);
    assert!(hash::check("new-password", &user.password).await);

    Ok(())
}

#[laravel::test]
async fn it_keeps_the_password_when_the_reset_is_declined(app: Application) -> laravel::Result<()> {
    create!(User {
        name: "Anthony",
        email: "anthony@example.com",
        password: "old-password",
    })
    .await?;

    app.command("user:create")
        .expects_confirmation("Reset its password?", false)
        .await
        .assert_successful();

    let user = User::query().first().await?.expect("the account still exists");

    assert!(hash::check("old-password", &user.password).await);

    Ok(())
}
