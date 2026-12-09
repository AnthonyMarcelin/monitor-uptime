export type ApiKey = {
    id: number;
    name: string;
    can_write: boolean;
    last_used_at: string | null;
    created_at: string;
};

export type NewApiKey = {
    name: string;
    token: string;
};
