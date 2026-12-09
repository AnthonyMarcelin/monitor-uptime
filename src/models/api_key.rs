use laravel::model::{BelongsTo, model};
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::User;

pub const TOKEN_PREFIX: &str = "mu_";

#[model]
pub struct ApiKey {
    pub id: u64,
    pub user_id: u64,
    pub name: String,
    #[serde(skip)]
    pub token_hash: String,
    #[default]
    pub can_write: bool,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl ApiKey {
    pub fn generate_token() -> String {
        format!("{TOKEN_PREFIX}{}", laravel::str::random(40))
    }

    pub fn hash(token: &str) -> String {
        hex::encode(Sha256::digest(token))
    }
}
