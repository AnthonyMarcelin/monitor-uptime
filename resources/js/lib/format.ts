export function formatDuration(ms: number): string {
    const minutes = Math.floor(ms / 60_000);

    if (minutes < 1) {
        return '< 1 min';
    }

    if (minutes < 60) {
        return `${minutes} min`;
    }

    const hours = Math.floor(minutes / 60);

    if (hours < 24) {
        return minutes % 60 === 0 ? `${hours} h` : `${hours} h ${minutes % 60} min`;
    }

    const days = Math.floor(hours / 24);

    return hours % 24 === 0 ? `${days} d` : `${days} d ${hours % 24} h`;
}

export function formatAgo(ms: number): string {
    const seconds = Math.max(0, Math.floor(ms / 1000));

    if (seconds < 60) {
        return `${seconds} s ago`;
    }

    return `${formatDuration(ms)} ago`;
}

export function formatInterval(seconds: number): string {
    if (seconds % 3600 === 0) {
        return `Every ${seconds / 3600} h`;
    }

    if (seconds % 60 === 0) {
        return `Every ${seconds / 60} min`;
    }

    return `Every ${seconds} s`;
}

export function formatUptime(percent: number | null): string {
    if (percent === null) {
        return 'No data';
    }

    return `${Math.floor(percent * 100) / 100}%`;
}

export function formatDateTime(iso: string): string {
    return new Date(iso).toLocaleString([], {
        month: 'short',
        day: 'numeric',
        hour: '2-digit',
        minute: '2-digit',
    });
}
