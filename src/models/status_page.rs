use laravel::model::{BelongsToMany, model};
use laravel::time::Timestamp;

use crate::models::Monitor;

#[model]
pub struct StatusPage {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub description: Option<String>,
    #[default]
    pub published: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many]
    pub monitors: BelongsToMany<Monitor>,
}
