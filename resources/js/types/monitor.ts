export type Monitor = {
    id: number;
    name: string;
    group_id: number | null;
    kind: MonitorKind;
    url: string | null;
    heartbeat_token: string | null;
    host: string | null;
    port: number | null;
    dns_record_type: DnsRecordType | null;
    dns_expected: string | null;
    grace_seconds: number;
    interval_seconds: number;
    timeout_seconds: number;
    status_code_min: number;
    status_code_max: number;
    follow_redirects: boolean;
    down_confirmations: number;
    required_keyword: string | null;
    forbidden_keyword: string | null;
    min_body_bytes: number | null;
    paused: boolean;
    status: MonitorStatus | null;
    status_changed_at: string | null;
    check_ssl: boolean;
    ssl_expires_at: string | null;
    ssl_error: string | null;
    check_domain: boolean;
    domain_expires_at: string | null;
    domain_error: string | null;
    repository: string | null;
    agent_notes: string | null;
};

export type MonitorKind = 'http' | 'heartbeat' | 'port' | 'ping' | 'dns';

export type DnsRecordType = 'a' | 'aaaa' | 'cname' | 'mx' | 'ns' | 'txt';

export type MonitorStatus = 'up' | 'down';

export type BarStatus = 'up' | 'down' | 'no_data';

export type Bar = {
    starts_at: string;
    ends_at: string;
    status: BarStatus;
    latency_ms: number | null;
};

export type MonitorRow = Monitor & {
    uptime: number | null;
    bars: Bar[];
    maintenance_until: string | null;
};

export type Period = '24h' | '7d' | '30d' | 'custom';

export type ListFilters = {
    period: Period;
    from: string | null;
    to: string | null;
};

export type Check = {
    id: number;
    checked_at: string;
    up: boolean;
    status_code: number | null;
    latency_ms: number | null;
    error: string | null;
};

export type Incident = {
    id: number;
    started_at: string;
    resolved_at: string | null;
    cause: string | null;
};

export type PeriodUptime = {
    period: '24h' | '7d' | '30d' | '365d';
    percent: number | null;
    incidents: number;
    downtime_seconds: number;
    mtbf_seconds: number | null;
};

export type LatencyPeriod = '1h' | '24h' | '7d' | '30d';

export type Latency = {
    period: LatencyPeriod;
    points: Bar[];
    average_ms: number | null;
    min_ms: number | null;
    max_ms: number | null;
};

export type Overview = {
    uptime: number | null;
    incidents: number;
    downtime_seconds: number;
};

export type LatestIncident = Incident & { monitor: Monitor };
