<script setup lang="ts">
import { Head, Link, router, usePoll } from '@inertiajs/vue3';
import { computed, nextTick, ref } from 'vue';

import ExpiryCard from '../../components/ExpiryCard.vue';
import LatencyChart from '../../components/LatencyChart.vue';
import MonitorStatus from '../../components/MonitorStatus.vue';
import { useNow } from '../../composables/useNow';
import AppLayout from '../../layouts/AppLayout.vue';
import { formatAgo, formatDateTime, formatDuration, formatInterval, formatUptime } from '../../lib/format';
import type { Check, Incident, Latency, LatencyPeriod, Monitor, PeriodUptime } from '../../types/monitor';

defineOptions({ layout: AppLayout });

const props = defineProps<{
    monitor: Monitor;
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

const usesHttps = computed(() => props.monitor.url.startsWith('https://'));

const hasDomainName = computed(() => {
    const host = new URL(props.monitor.url).hostname;

    return !/^[\d.]+$/.test(host) && !host.startsWith('[');
});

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
                    :href="monitor.url"
                    target="_blank"
                    rel="noopener noreferrer"
                    class="truncate rounded-sm font-mono text-[0.8125rem] hover:text-zinc-900 hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-600 dark:hover:text-zinc-100"
                >
                    {{ monitor.url }}
                </a>
                <span aria-hidden="true">·</span>
                <span>HTTP, {{ formatInterval(monitor.interval_seconds).toLowerCase() }}</span>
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
            <MonitorStatus :monitor="monitor" :now="now" class="mt-2 text-base" />
        </div>

        <div class="min-w-0 px-5 py-4">
            <h2 class="text-xs font-medium tracking-wide text-zinc-500 uppercase">Last check</h2>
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
            <p v-else class="mt-2 text-base text-zinc-600 dark:text-zinc-400">Not checked yet</p>
        </div>

        <div class="min-w-0 px-5 py-4">
            <h2 class="text-xs font-medium tracking-wide text-zinc-500 uppercase">Last 24 hours</h2>
            <template v-if="lastDay">
                <p class="mt-2 text-base tabular-nums">{{ formatUptime(lastDay.percent) }}</p>
                <p class="mt-0.5 text-sm text-zinc-600 dark:text-zinc-400">{{ uptimeDetail(lastDay) }}</p>
            </template>
        </div>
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
            </div>
        </dl>
    </section>

    <section class="mt-8">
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

    <LatencyChart class="mt-8" :latency="latency" :loading="loadingLatency" @change-period="changeLatencyPeriod" />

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
