export type MaintenanceKind = 'once' | 'daily' | 'weekly' | 'monthly';

export type MaintenanceWindow = {
    id: number;
    name: string;
    kind: MaintenanceKind;
    timezone: string;
    start_date: string | null;
    start_time: string;
    duration_minutes: number;
    weekdays: number;
    day_of_month: number | null;
};

export type MaintenanceWindowRow = MaintenanceWindow & {
    monitors_count: number;
    active_until: string | null;
};
