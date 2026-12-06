import type { Monitor } from '../types/monitor';

export function monitorTarget(monitor: Monitor): string | null {
    if (monitor.kind === 'port' && monitor.host !== null && monitor.port !== null) {
        return `${monitor.host}:${monitor.port}`;
    }

    return monitor.url;
}
