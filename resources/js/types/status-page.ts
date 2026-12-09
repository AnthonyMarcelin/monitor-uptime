import type { Bar } from './monitor';

export type StatusPage = {
    id: number;
    name: string;
    slug: string;
    description: string | null;
    published: boolean;
};

export type StatusPageRow = StatusPage & {
    monitors_count: number;
};

export type PublicStatus = 'up' | 'down' | 'paused' | 'pending' | 'maintenance';

export type Overall = 'operational' | 'partial_outage' | 'major_outage';

export type PublicMonitor = {
    name: string;
    status: PublicStatus;
    uptime: number | null;
    bars: Bar[];
};

export type PublicIncident = {
    id: number;
    monitor: string;
    started_at: string;
    resolved_at: string | null;
};
