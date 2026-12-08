use laravel::model::{BelongsTo, BelongsToMany, HasMany, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{AlertContact, Incident, MaintenanceWindow, MonitorGroup, StatusPage};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MonitorStatus {
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum MonitorKind {
    #[default]
    Http,
    Heartbeat,
    Port,
    Ping,
    Dns,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum DnsRecordType {
    A,
    Aaaa,
    Cname,
    Mx,
    Ns,
    Txt,
}

#[model]
pub struct Monitor {
    pub id: u64,
    pub name: String,
    pub group_id: Option<u64>,
    #[default]
    pub kind: MonitorKind,
    pub url: Option<String>,
    pub heartbeat_token: Option<String>,
    pub host: Option<String>,
    pub port: Option<i32>,
    pub dns_record_type: Option<DnsRecordType>,
    pub dns_expected: Option<String>,
    #[default]
    pub grace_seconds: i32,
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
    pub status: Option<MonitorStatus>,
    #[default]
    pub failure_streak: i16,
    pub status_changed_at: Option<Timestamp>,
    pub first_checked_at: Option<Timestamp>,
    #[default]
    pub check_ssl: bool,
    pub ssl_expires_at: Option<Timestamp>,
    pub ssl_error: Option<String>,
    pub ssl_checked_at: Option<Timestamp>,
    pub ssl_reminded_days: Option<i16>,
    #[default]
    pub check_domain: bool,
    pub domain_expires_at: Option<Timestamp>,
    pub domain_error: Option<String>,
    pub domain_checked_at: Option<Timestamp>,
    pub domain_reminded_days: Option<i16>,
    pub repository: Option<String>,
    pub agent_notes: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub group: BelongsTo<Option<MonitorGroup>>,

    #[has_many]
    pub incidents: HasMany<Incident>,

    #[belongs_to_many]
    pub alert_contacts: BelongsToMany<AlertContact>,

    #[belongs_to_many]
    pub status_pages: BelongsToMany<StatusPage>,

    #[belongs_to_many]
    pub maintenance_windows: BelongsToMany<MaintenanceWindow>,
}

impl Monitor {
    pub fn target(&self) -> String {
        match (self.kind, &self.url, &self.host, self.port) {
            (MonitorKind::Port, _, Some(host), Some(port)) => format!("{host}:{port}"),
            (MonitorKind::Ping | MonitorKind::Dns, _, Some(host), _) => host.clone(),
            (_, Some(url), _, _) => url.clone(),
            _ => format!("The heartbeat of {}", self.name),
        }
    }
}
