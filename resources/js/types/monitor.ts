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
};
