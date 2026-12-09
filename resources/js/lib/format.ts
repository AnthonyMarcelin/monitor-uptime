const HOUR = 3_600_000;
const DAY = 24 * HOUR;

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

export function formatDate(iso: string): string {
    return new Date(iso).toLocaleDateString([], { year: 'numeric', month: 'short', day: 'numeric' });
}

function time(iso: string): string {
    return new Date(iso).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}

export function formatTimeOrDateTime(iso: string): string {
    const isToday = new Date(iso).toDateString() === new Date().toDateString();

    return isToday ? time(iso) : formatDateTime(iso);
}

function localDay(iso: string): string {
    return new Date(iso).toLocaleDateString([], { month: 'short', day: 'numeric' });
}

function utcDay(iso: string): string {
    return new Date(iso).toLocaleDateString([], { month: 'short', day: 'numeric', timeZone: 'UTC' });
}

export function formatRange(range: { starts_at: string; ends_at: string }): string {
    const start = new Date(range.starts_at);
    const duration = new Date(range.ends_at).getTime() - start.getTime();

    if (duration < DAY) {
        const hours = `${time(range.starts_at)} – ${time(range.ends_at)}`;
        const isToday = start.toDateString() === new Date().toDateString();

        return isToday && duration < 6 * HOUR ? hours : `${localDay(range.starts_at)}, ${hours}`;
    }

    const lastDay = new Date(new Date(range.ends_at).getTime() - DAY).toISOString();

    return duration === DAY ? utcDay(range.starts_at) : `${utcDay(range.starts_at)} – ${utcDay(lastDay)}`;
}
