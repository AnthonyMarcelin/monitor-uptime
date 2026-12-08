use laravel::model::{BelongsToMany, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::Monitor;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum AlertKind {
    Email,
    Ntfy,
    Slack,
    Discord,
    Telegram,
    Webhook,
}

#[model]
pub struct AlertContact {
    pub id: u64,
    pub name: String,
    pub kind: AlertKind,
    pub target: String,
    #[default]
    pub enabled: bool,
    #[serde(skip)]
    pub secret: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many]
    pub monitors: BelongsToMany<Monitor>,
}
