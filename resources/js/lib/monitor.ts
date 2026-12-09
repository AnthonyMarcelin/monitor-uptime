import type { DnsRecordType, Monitor } from '../types/monitor';

export const dnsRecordLabels: Record<DnsRecordType, string> = {
    a: 'A',
    aaaa: 'AAAA',
    cname: 'CNAME',
    mx: 'MX',
    ns: 'NS',
    txt: 'TXT',
};

export function monitorTarget(monitor: Monitor): string | null {
    if (monitor.kind === 'port' && monitor.host !== null && monitor.port !== null) {
        return `${monitor.host}:${monitor.port}`;
    }

    if (monitor.kind === 'ping' || monitor.kind === 'dns') {
        return monitor.host;
    }

    return monitor.url;
}
