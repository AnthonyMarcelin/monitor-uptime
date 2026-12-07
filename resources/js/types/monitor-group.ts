export type MonitorGroup = {
    id: number;
    name: string;
};

export type MonitorGroupRow = MonitorGroup & {
    monitors_count: number;
};
