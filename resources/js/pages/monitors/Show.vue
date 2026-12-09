<script setup lang="ts">
import { Head, Link, router, usePoll } from '@inertiajs/vue3';
import { computed, nextTick, onUnmounted, ref } from 'vue';

import ExpiryCard from '../../components/ExpiryCard.vue';
import LatencyChart from '../../components/LatencyChart.vue';
import MonitorStatus from '../../components/MonitorStatus.vue';
import { useNow } from '../../composables/useNow';
import AppLayout from '../../layouts/AppLayout.vue';
import { dnsRecordLabels, monitorTarget } from '../../lib/monitor';
import { formatAgo, formatDateTime, formatDuration, formatInterval, formatUptime } from '../../lib/format';
import type { Check, Incident, Latency, LatencyPeriod, Monitor, MonitorKind, PeriodUptime } from '../../types/monitor';

defineOptions({ layout: AppLayout });

const props = defineProps<{
    monitor: Monitor;
    heartbeat_url: string | null;
    maintenance_until: string | null;
    last_check: Check | null;
    uptimes: PeriodUptime[];
    incidents: Incident[];
    latency: Latency;
}>();

usePoll(30_000);

const now = useNow(5_000);

const periodLabels: Record<PeriodUptime['period'], string> = {
    '24h': 'Last 24 hours',
    '7d': 'Last 7 days',
    '30d': 'Last 30 days',
    '365d': 'Last 365 days',
};

const isHttp = computed(() => props.monitor.kind === 'http');
const isHeartbeat = computed(() => props.monitor.kind === 'heartbeat');

const kindLabels: Record<MonitorKind, string> = {
    http: 'HTTP',
    port: 'TCP port',
    ping: 'Ping',
    heartbeat: 'Heartbeat',
    dns: 'DNS',
};

const kindLabel = computed(() =>
    props.monitor.kind === 'dns' && props.monitor.dns_record_type
        ? `DNS ${dnsRecordLabels[props.monitor.dns_record_type]}`
        : kindLabels[props.monitor.kind],
);

const dnsExpected = computed(() => props.monitor.dns_expected?.split('\n') ?? []);

const usesHttps = computed(() => props.monitor.url?.startsWith('https://') ?? false);

const hasDomainName = computed(() => {
    if (!props.monitor.url) {
        return false;
    }

    const host = new URL(props.monitor.url).hostname;

    return !/^[\d.]+$/.test(host) && !host.startsWith('[');
});

const togglingPause = ref(false);

function togglePause() {
    togglingPause.value = true;

    router.post(
        '/monitors/bulk',
        { action: props.monitor.paused ? 'resume' : 'pause', monitor_ids: [props.monitor.id] },
        {
            preserveScroll: true,
            onFinish: () => {
                togglingPause.value = false;
            },
        },
    );
}

const cronLine = computed(() => `0 3 * * * /path/to/job.sh && curl -fsS -m 10 --retry 3 ${props.heartbeat_url}`);

type CopyTarget = 'ping-url' | 'cron-line';

const copied = ref<{ target: CopyTarget; ok: boolean } | null>(null);
let copiedTimer: ReturnType<typeof setTimeout> | undefined;

async function copy(target: CopyTarget) {
    const element = document.getElementById(target);

    if (!element) {
        return;
    }

    try {
        await navigator.clipboard.writeText(element.textContent ?? '');
        copied.value = { target, ok: true };
    } catch {
        window.getSelection()?.selectAllChildren(element);
        copied.value = { target, ok: false };
    }

    clearTimeout(copiedTimer);
    copiedTimer = setTimeout(() => (copied.value = null), 4000);
}

function copyLabel(target: CopyTarget): string {
    if (copied.value?.target !== target) {
        return 'Copy';
    }

    return copied.value.ok ? 'Copied' : 'Selected';
}

const copyAnnouncement = computed(() => {
    if (!copied.value) {
        return '';
    }

    return copied.value.ok
        ? 'Copied to clipboard'
        : 'The browser blocked copying. The text is selected: press Ctrl+C or Cmd+C.';
});

onUnmounted(() => clearTimeout(copiedTimer));

const lastDay = computed(() => props.uptimes.find((uptime) => uptime.period === '24h'));
const longerPeriods = computed(() => props.uptimes.filter((uptime) => uptime.period !== '24h'));

function uptimeDetail(uptime: PeriodUptime): string {
    if (uptime.percent === null) {
        return 'No checks in this period';
    }

    const incidents = uptime.incidents === 1 ? '1 incident' : `${uptime.incidents} incidents`;
    const downtime =
        uptime.downtime_seconds === 0 ? 'no downtime' : `${formatDuration(uptime.downtime_seconds * 1000)} down`;

    return `${incidents}, ${downtime}`;
}

function checkResult(check: Check): string {
    const parts = [];

    if (check.status_code !== null) {
        parts.push(`${check.status_code}`);
    }

    if (check.latency_ms !== null) {
        parts.push(`${check.latency_ms} ms`);
    }

    return parts.join(' · ');
}

function incidentDuration(incident: Incident): string {
    const end = incident.resolved_at === null ? now.value : new Date(incident.resolved_at).getTime();

    return formatDuration(end - new Date(incident.started_at).getTime());
}

const loadingLatency = ref(false);

function changeLatencyPeriod(period: LatencyPeriod) {
    router.get(`/monitors/${props.monitor.id}`, period === '24h' ? {} : { latency: period }, {
        only: ['latency'],
        preserveState: true,
        preserveScroll: true,
        replace: true,
        onStart: () => (loadingLatency.value = true),
        onFinish: () => (loadingLatency.value = false),
    });
}

const confirmingDelete = ref(false);
const deleting = ref(false);

async function askToDelete() {
    confirmingDelete.value = true;
    await nextTick();
    document.getElementById('cancel-delete')?.focus();
}

async function cancelDelete() {
    confirmingDelete.value = false;
    await nextTick();
    document.getElementById('delete')?.focus();
}

function confirmDelete() {
    deleting.value = true;

    router.delete(`/monitors/${props.monitor.id}`, {
        onFinish: () => (deleting.value = false),
    });
}
</script>

<template>
    <Head :title="monitor.name" />

    <Link
        href="/monitors"
        class="text-sm text-zinc-600 hover:text-zinc-900 focus-visible:underline focus-visible:outline-none dark:text-zinc-400 dark:hover:text-zinc-100"
    >
        <span aria-hidden="true">←</span> Monitors
    </Link>

    <div class="mt-2 flex flex-col gap-4 sm:flex-row sm:items-start sm:justify-between">
        <div class="min-w-0">
            <h1 class="truncate text-2xl font-semibold tracking-tight">{{ monitor.name }}</h1>
            <p class="mt-1 flex flex-wrap items-center gap-x-2 text-sm text-zinc-600 dark:text-zinc-400">
                <a
                    v-if="monitor.url"
                    :href="monitor.url"
                    target="_blank"
                    rel="noopener noreferrer"
                    class="truncate rounded-sm font-mono text-[0.8125rem] hover:text-zinc-900 hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-600 dark:hover:text-zinc-100"
                >
                    {{ monitor.url }}
                </a>
                <span
                    v-if="monitor.kind === 'port' || monitor.kind === 'ping' || monitor.kind === 'dns'"
                    class="truncate font-mono text-[0.8125rem]"
                >
                    {{ monitorTarget(monitor) }}
                </span>
                <span v-if="!isHeartbeat" aria-hidden="true">·</span>
                <span v-if="!isHeartbeat">
                    {{ kindLabel }}, {{ formatInterval(monitor.interval_seconds).toLowerCase() }}
                </span>
                <span v-else>
                    Heartbeat, expected {{ formatInterval(monitor.interval_seconds).toLowerCase() }}
                    <template v-if="monitor.grace_seconds > 0">
                        + {{ formatDuration(monitor.grace_seconds * 1000) }} grace
                    </template>
                </span>
            </p>
        </div>

        <div v-if="confirmingDelete" class="flex shrink-0 items-center gap-2" @keydown.esc="cancelDelete">
            <span class="text-sm text-zinc-700 dark:text-zinc-300">Delete this monitor?</span>
            <button id="cancel-delete" type="button" class="btn btn-secondary" @click="cancelDelete">Cancel</button>
            <button type="button" class="btn btn-danger" :disabled="deleting" @click="confirmDelete">
                {{ deleting ? 'Deleting…' : 'Delete' }}
            </button>
        </div>
        <div v-else class="flex shrink-0 gap-2">
            <button type="button" class="btn btn-secondary" :disabled="togglingPause" @click="togglePause">
                {{ monitor.paused ? 'Resume' : 'Pause' }}
            </button>
            <Link :href="`/monitors/${monitor.id}/edit`" class="btn btn-secondary">Edit</Link>
            <button
                id="delete"
                type="button"
                class="btn btn-secondary text-red-700 dark:text-red-400"
                @click="askToDelete"
            >
                Delete
            </button>
        </div>
    </div>

    <section
        aria-label="Current state"
        class="mt-6 grid divide-y divide-zinc-200 rounded-lg border border-zinc-200 bg-white sm:grid-cols-3 sm:divide-x sm:divide-y-0 dark:divide-zinc-800 dark:border-zinc-800 dark:bg-zinc-900"
    >
        <div class="min-w-0 px-5 py-4">
            <h2 class="text-xs font-medium tracking-wide text-zinc-500 uppercase">Current status</h2>
            <MonitorStatus
                :monitor="monitor"
                :now="now"
                :maintenance-until="maintenance_until"
                class="mt-2 text-base"
            />
        </div>

        <div class="min-w-0 px-5 py-4">
            <h2 class="text-xs font-medium tracking-wide text-zinc-500 uppercase">
                {{ isHeartbeat ? 'Last ping' : 'Last check' }}
            </h2>
            <template v-if="last_check">
                <p class="mt-2 text-base tabular-nums">
                    {{ formatAgo(now - new Date(last_check.checked_at).getTime()) }}
                </p>
                <p
                    v-if="last_check.error"
                    class="mt-0.5 truncate text-sm text-red-700 dark:text-red-400"
                    :title="last_check.error"
                >
                    {{ last_check.error }}
                </p>
                <p v-else class="mt-0.5 text-sm text-zinc-600 tabular-nums dark:text-zinc-400">
                    {{ checkResult(last_check) }}
                </p>
            </template>
            <p v-else class="mt-2 text-base text-zinc-600 dark:text-zinc-400">
                {{ isHeartbeat ? 'No ping yet' : 'Not checked yet' }}
            </p>
        </div>

        <div class="min-w-0 px-5 py-4">
            <h2 class="text-xs font-medium tracking-wide text-zinc-500 uppercase">Last 24 hours</h2>
            <template v-if="lastDay">
                <p class="mt-2 text-base tabular-nums">{{ formatUptime(lastDay.percent) }}</p>
                <p class="mt-0.5 text-sm text-zinc-600 dark:text-zinc-400">{{ uptimeDetail(lastDay) }}</p>
            </template>
        </div>
    </section>

    <section
        v-if="heartbeat_url"
        aria-labelledby="ping-url-title"
        class="mt-6 rounded-lg border border-zinc-200 bg-white px-5 py-4 dark:border-zinc-800 dark:bg-zinc-900"
    >
        <h2 id="ping-url-title" class="text-base font-semibold">Ping URL</h2>
        <p class="mt-1 text-sm text-zinc-600 dark:text-zinc-400">
            Call this URL (GET, POST or HEAD) each time your job finishes. Keep it secret: anyone with it can mark the
            monitor up.
        </p>

        <div class="mt-3 flex items-center gap-2">
            <code
                id="ping-url"
                class="min-w-0 flex-1 truncate rounded-md border border-zinc-200 bg-zinc-50 px-3 py-2 font-mono text-[0.8125rem] dark:border-zinc-800 dark:bg-zinc-950"
                >{{ heartbeat_url }}</code
            >
            <button type="button" class="btn btn-secondary shrink-0" @click="copy('ping-url')">
                {{ copyLabel('ping-url') }}
            </button>
        </div>

        <h3 class="mt-4 text-sm font-medium">Example crontab line</h3>
        <p class="mt-1 text-sm text-zinc-600 dark:text-zinc-400">
            <code class="font-mono text-[0.8125rem]">&amp;&amp;</code> pings only when the job succeeds, so a failed run
            also raises an alert.
        </p>
        <div class="mt-2 flex items-start gap-2">
            <pre
                class="min-w-0 flex-1 overflow-x-auto rounded-md border border-zinc-200 bg-zinc-50 px-3 py-2 font-mono text-[0.8125rem] dark:border-zinc-800 dark:bg-zinc-950"
            ><code id="cron-line">{{ cronLine }}</code></pre>
            <button type="button" class="btn btn-secondary shrink-0" @click="copy('cron-line')">
                {{ copyLabel('cron-line') }}
            </button>
        </div>
        <p
            class="mt-2 min-h-5 text-sm text-zinc-600 dark:text-zinc-400"
            :class="{ 'sr-only': copied?.ok !== false }"
            aria-live="polite"
        >
            {{ copyAnnouncement }}
        </p>
    </section>

    <section
        v-if="monitor.kind === 'dns' && monitor.dns_record_type"
        aria-labelledby="dns-expected-title"
        class="mt-6 rounded-lg border border-zinc-200 bg-white px-5 py-4 dark:border-zinc-800 dark:bg-zinc-900"
    >
        <h2 id="dns-expected-title" class="text-base font-semibold">
            Expected {{ dnsRecordLabels[monitor.dns_record_type] }} records
        </h2>
        <ul v-if="dnsExpected.length > 0" class="mt-2 space-y-1">
            <li
                v-for="value in dnsExpected"
                :key="value"
                class="truncate font-mono text-[0.8125rem] text-zinc-700 dark:text-zinc-300"
            >
                {{ value }}
            </li>
        </ul>
        <p v-else class="mt-1 text-sm text-zinc-600 dark:text-zinc-400">
            Any value counts as up. The monitor only goes down when {{ monitor.host }} has no
            {{ dnsRecordLabels[monitor.dns_record_type] }} record.
        </p>
    </section>

    <section class="mt-8">
        <h2 class="text-base font-semibold">Uptime</h2>
        <dl class="mt-3 grid gap-3 sm:grid-cols-3">
            <div
                v-for="uptime in longerPeriods"
                :key="uptime.period"
                class="rounded-lg border border-zinc-200 bg-white px-5 py-4 dark:border-zinc-800 dark:bg-zinc-900"
            >
                <dt class="text-sm text-zinc-600 dark:text-zinc-400">{{ periodLabels[uptime.period] }}</dt>
                <dd class="mt-1 text-2xl font-semibold tracking-tight tabular-nums">
                    {{ formatUptime(uptime.percent) }}
                </dd>
                <dd class="mt-0.5 text-sm text-zinc-600 dark:text-zinc-400">{{ uptimeDetail(uptime) }}</dd>
                <dd v-if="uptime.mtbf_seconds !== null" class="text-sm text-zinc-600 tabular-nums dark:text-zinc-400">
                    <abbr title="Mean time between failures" class="no-underline">MTBF</abbr>
                    {{ formatDuration(uptime.mtbf_seconds * 1000) }}
                </dd>
            </div>
        </dl>
    </section>

    <section v-if="isHttp" class="mt-8">
        <h2 class="text-base font-semibold">Expiry</h2>
        <dl class="mt-3 grid gap-3 sm:grid-cols-2">
            <ExpiryCard
                label="SSL certificate"
                :enabled="monitor.check_ssl"
                :expires-at="monitor.ssl_expires_at"
                :error="monitor.ssl_error"
                :empty-text="usesHttps ? 'Not checked yet' : 'Not used over HTTP'"
                :now="now"
            />
            <ExpiryCard
                label="Domain"
                :enabled="monitor.check_domain"
                :expires-at="monitor.domain_expires_at"
                :error="monitor.domain_error"
                :empty-text="hasDomainName ? 'Not checked yet' : 'No domain name'"
                :now="now"
            />
        </dl>
    </section>

    <LatencyChart
        v-if="!isHeartbeat"
        class="mt-8"
        :latency="latency"
        :loading="loadingLatency"
        @change-period="changeLatencyPeriod"
    />

    <section class="mt-8">
        <h2 class="text-base font-semibold">Incidents</h2>

        <div
            class="mt-3 overflow-hidden rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900"
        >
            <p v-if="incidents.length === 0" class="px-5 py-8 text-center text-sm text-zinc-600 dark:text-zinc-400">
                No incidents recorded.
            </p>

            <table v-else class="w-full table-fixed text-left text-sm">
                <thead class="bg-zinc-50 text-xs font-medium tracking-wide text-zinc-500 uppercase dark:bg-zinc-900/60">
                    <tr>
                        <th scope="col" class="w-36 px-4 py-2.5 sm:w-44">Started</th>
                        <th scope="col" class="w-32 px-4 py-2.5 sm:w-44">Duration</th>
                        <th scope="col" class="px-4 py-2.5">Cause</th>
                    </tr>
                </thead>
                <tbody>
                    <tr
                        v-for="incident in incidents"
                        :key="incident.id"
                        class="border-t border-zinc-200 dark:border-zinc-800"
                        :class="{ 'bg-red-50 dark:bg-red-950/30': incident.resolved_at === null }"
                    >
                        <td class="px-4 py-3 tabular-nums">{{ formatDateTime(incident.started_at) }}</td>
                        <td class="px-4 py-3 tabular-nums">
                            <span
                                v-if="incident.resolved_at === null"
                                class="font-medium text-red-700 dark:text-red-400"
                            >
                                Ongoing, {{ incidentDuration(incident) }}
                            </span>
                            <span v-else>{{ incidentDuration(incident) }}</span>
                        </td>
                        <td class="truncate px-4 py-3 text-zinc-700 dark:text-zinc-300" :title="incident.cause ?? ''">
                            {{ incident.cause ?? 'Unknown' }}
                        </td>
                    </tr>
                </tbody>
            </table>
        </div>
    </section>
</template>
