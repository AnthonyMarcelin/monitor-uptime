use laravel::console::{Console, command};
use laravel::model::{create, update};

use crate::models::User;

const MIN_PASSWORD_LENGTH: usize = 8;

#[command("user:create")]
pub async fn create_user(console: &mut Console) -> laravel::Result<()> {
    match User::query().first().await? {
        Some(mut user) => {
            console.info(format!("An account already exists ({}).", user.email));

            if !console.confirm("Reset its password?").default(false).await? {
                return Ok(());
            }

            let password = ask_password(console, "New password").await?;

            update!(user { password: &password }).await?;
            console.success("Password reset.");
        }
        None => {
            let name = console.ask("Name").required(true).await?;
            let email = console
                .ask("Email address")
                .required(true)
                .validate(|email: &String| {
                    if email.contains('@') {
                        Ok(())
                    } else {
                        Err("Enter an email address.")
                    }
                })
                .await?;
            let password = ask_password(console, "Password").await?;

            create!(User {
                name: &name,
                email: &email,
                password: &password,
            })
            .await?;
            console.success("Account created.");
        }
    }

    Ok(())
}

async fn ask_password(console: &mut Console, label: &str) -> laravel::Result<String> {
    let password = console
        .password(label)
        .required(true)
        .validate(|password: &String| {
            if password.len() >= MIN_PASSWORD_LENGTH {
                Ok(())
            } else {
                Err("Use at least eight characters.")
            }
        })
        .await?;

    Ok(password)
}
