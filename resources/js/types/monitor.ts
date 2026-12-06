export type Monitor = {
    id: number;
    name: string;
    url: string;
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
};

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
};

export type Period = '24h' | '7d' | '30d' | 'custom';

export type ListFilters = {
    period: Period;
    from: string | null;
    to: string | null;
};
