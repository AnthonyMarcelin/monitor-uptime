use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Monitor {
    pub id: u64,
    pub name: String,
    pub url: String,
    #[default]
    pub interval_seconds: i32,
    #[default]
    pub timeout_seconds: i32,
    #[default]
    pub status_code_min: i16,
    #[default]
    pub status_code_max: i16,
    #[default]
    pub follow_redirects: bool,
    pub required_keyword: Option<String>,
    pub forbidden_keyword: Option<String>,
    pub min_body_bytes: Option<i32>,
    #[default]
    pub down_confirmations: i16,
    #[default]
    pub paused: bool,
    pub next_check_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
