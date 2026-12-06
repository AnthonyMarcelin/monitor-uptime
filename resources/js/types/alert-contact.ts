export type AlertKind = 'email' | 'ntfy';

export type AlertContact = {
    id: number;
    name: string;
    kind: AlertKind;
    target: string;
    enabled: boolean;
};

export type Toast = {
    kind: 'success' | 'error';
    message: string;
};
