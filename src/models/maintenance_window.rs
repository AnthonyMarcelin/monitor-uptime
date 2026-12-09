use laravel::model::{BelongsToMany, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::{Date, Time};
use serde::{Deserialize, Serialize};

use crate::models::Monitor;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MaintenanceKind {
    Once,
    Daily,
    Weekly,
    Monthly,
}

#[model]
pub struct MaintenanceWindow {
    pub id: u64,
    pub name: String,
    pub kind: MaintenanceKind,
    pub timezone: String,
    pub start_date: Option<Date>,
    pub start_time: Time,
    pub duration_minutes: i32,
    #[default]
    pub weekdays: i16,
    pub day_of_month: Option<i16>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many]
    pub monitors: BelongsToMany<Monitor>,
}
