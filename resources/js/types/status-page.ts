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
