export type ApiKey = {
    id: number;
    name: string;
    last_used_at: string | null;
    created_at: string;
};

export type NewApiKey = {
    name: string;
    token: string;
};
