use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Check {
    pub id: u64,
    pub monitor_id: u64,
    pub checked_at: Timestamp,
    pub up: bool,
    pub status_code: Option<i16>,
    pub latency_ms: Option<i32>,
    pub error: Option<String>,
}
