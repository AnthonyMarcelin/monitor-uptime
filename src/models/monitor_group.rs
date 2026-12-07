use laravel::model::{HasMany, model};
use laravel::time::Timestamp;

use crate::models::Monitor;

#[model]
pub struct MonitorGroup {
    pub id: u64,
    pub name: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[has_many(foreign_key = "group_id")]
    pub monitors: HasMany<Monitor>,
}
