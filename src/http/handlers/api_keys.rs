use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::validation::ValidatesRequest;
use serde::Serialize;

use crate::models::{ApiKey, User};

#[laravel::input]
pub struct ApiKeyForm {
    #[validate(required, max_length(255))]
    name: String,

    #[serde(default)]
    can_write: bool,
}

impl ValidatesRequest for ApiKeyForm {
    async fn authorize(request: &Request) -> laravel::Result<bool> {
        request.authenticated().await
    }
}

#[derive(Serialize)]
struct NewKey {
    name: String,
    token: String,
}

pub async fn index() -> laravel::Result<Page> {
    let keys = ApiKey::query().order_by(ApiKey::name).get().await?;

    Ok(inertia::render("api-keys/Index", props! { keys }))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<ApiKeyForm>,
) -> laravel::Result<Redirect> {
    let token = ApiKey::generate_token();
    let name = form.name.trim().to_string();

    create!(ApiKey {
        user_id: user.id,
        name: name.as_str(),
        token_hash: ApiKey::hash(&token),
        can_write: form.can_write,
    })
    .await?;

    inertia::flash("new_key", NewKey { name, token })?;

    Ok(redirect!(index))
}

pub async fn destroy(api_key: ApiKey) -> laravel::Result<Redirect> {
    api_key.delete().await?;

    Ok(redirect!(index))
}
