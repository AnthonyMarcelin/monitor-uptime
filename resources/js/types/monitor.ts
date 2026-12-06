export type Monitor = {
    id: number;
    name: string;
    url: string;
    interval_seconds: number;
    timeout_seconds: number;
    status_code_min: number;
    status_code_max: number;
    follow_redirects: boolean;
};
