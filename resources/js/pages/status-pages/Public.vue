<script setup lang="ts">
import { Head, usePoll } from '@inertiajs/vue3';
import { computed } from 'vue';

import PublicLayout from '../../layouts/PublicLayout.vue';
import { formatDateTime, formatDuration, formatRange, formatUptime } from '../../lib/format';
import type { Bar, BarStatus } from '../../types/monitor';
import type { Overall, PublicIncident, PublicMonitor, PublicStatus } from '../../types/status-page';

defineOptions({ layout: PublicLayout });

const props = defineProps<{
    page: { name: string; description: string | null };
    overall: Overall;
    monitors: PublicMonitor[];
    incidents: PublicIncident[];
}>();

usePoll(60_000);

const MOBILE_BARS = 30;

const banners: Record<Overall, { label: string; classes: string; dot: string }> = {
    operational: {
        label: 'All systems operational',
        classes:
            'border-emerald-200 bg-emerald-50 text-emerald-900 dark:border-emerald-900 dark:bg-emerald-950/40 dark:text-emerald-200',
        dot: 'bg-emerald-500',
    },
    partial_outage: {
        label: 'Partial outage',
        classes:
            'border-amber-200 bg-amber-50 text-amber-900 dark:border-amber-900 dark:bg-amber-950/40 dark:text-amber-200',
        dot: 'bg-amber-500',
    },
    major_outage: {
        label: 'Major outage',
        classes: 'border-red-200 bg-red-50 text-red-900 dark:border-red-900 dark:bg-red-950/40 dark:text-red-200',
        dot: 'bg-red-600',
    },
};

const banner = computed(() => banners[props.overall]);

const statuses: Record<PublicStatus, { label: string; classes: string }> = {
    up: { label: 'Operational', classes: 'text-emerald-700 dark:text-emerald-400' },
    down: { label: 'Down', classes: 'font-medium text-red-700 dark:text-red-400' },
    paused: { label: 'Paused', classes: 'text-zinc-600 dark:text-zinc-400' },
    pending: { label: 'Not checked yet', classes: 'text-zinc-600 dark:text-zinc-400' },
    maintenance: { label: 'Under maintenance', classes: 'text-sky-700 dark:text-sky-400' },
};

const barColors: Record<BarStatus, string> = {
    up: 'bg-emerald-500',
    down: 'bg-red-600',
    no_data: 'bg-zinc-200 dark:bg-zinc-700',
};

const barLabels: Record<BarStatus, string> = {
    up: 'No downtime',
    down: 'Downtime',
    no_data: 'No data',
};

function barClasses(bar: Bar, index: number, total: number): string[] {
    const classes = [barColors[bar.status]];

    if (index < total - MOBILE_BARS) {
        classes.push('hidden sm:block');
    }

    return classes;
}

function incidentDuration(incident: PublicIncident): string {
    if (incident.resolved_at === null) {
        return 'Ongoing';
    }

    const ms = new Date(incident.resolved_at).getTime() - new Date(incident.started_at).getTime();

    return `Lasted ${formatDuration(ms)}`;
}
</script>

<template>
    <Head :title="`${page.name} status`" />

    <header>
        <h1 class="text-2xl font-semibold tracking-tight sm:text-3xl">{{ page.name }}</h1>
        <p v-if="page.description" class="mt-2 max-w-prose text-zinc-600 dark:text-zinc-400">
            {{ page.description }}
        </p>
    </header>

    <div
        v-if="monitors.length > 0"
        class="mt-8 flex items-center gap-3 rounded-lg border px-5 py-4"
        :class="banner.classes"
        role="status"
    >
        <span class="size-2.5 shrink-0 rounded-full" :class="banner.dot" aria-hidden="true" />
        <p class="text-base font-semibold">{{ banner.label }}</p>
    </div>

    <section class="mt-6 rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
        <h2 class="sr-only">Services</h2>

        <p v-if="monitors.length === 0" class="px-5 py-12 text-center text-sm text-zinc-600 dark:text-zinc-400">
            No services are listed on this page yet.
        </p>

        <ul v-else>
            <li
                v-for="(monitor, position) in monitors"
                :key="position"
                class="border-zinc-200 px-5 py-4 not-first:border-t dark:border-zinc-800"
            >
                <div class="flex items-baseline justify-between gap-4">
                    <h3 class="min-w-0 truncate font-medium">{{ monitor.name }}</h3>
                    <span class="shrink-0 text-sm" :class="statuses[monitor.status].classes">
                        {{ statuses[monitor.status].label }}
                    </span>
                </div>

                <div class="mt-3 flex h-8 gap-px" aria-hidden="true">
                    <span
                        v-for="(bar, index) in monitor.bars"
                        :key="bar.starts_at"
                        class="flex-1 rounded-[1px]"
                        :class="barClasses(bar, index, monitor.bars.length)"
                        :title="`${formatRange(bar)} · ${barLabels[bar.status]}`"
                    />
                </div>

                <div class="mt-1.5 flex justify-between text-xs text-zinc-500 tabular-nums">
                    <span class="sm:hidden">{{ MOBILE_BARS }} days ago</span>
                    <span class="hidden sm:inline">{{ monitor.bars.length }} days ago</span>
                    <span class="text-zinc-700 dark:text-zinc-300">
                        <span class="sr-only">Uptime over {{ monitor.bars.length }} days:</span>
                        {{ formatUptime(monitor.uptime) }} uptime
                    </span>
                    <span>Today</span>
                </div>
            </li>
        </ul>
    </section>

    <section class="mt-10">
        <h2 class="text-sm font-semibold">Incidents in the last 30 days</h2>

        <p v-if="incidents.length === 0" class="mt-3 text-sm text-zinc-600 dark:text-zinc-400">
            No incidents. Everything ran smoothly.
        </p>

        <ol v-else class="mt-3 space-y-2">
            <li
                v-for="incident in incidents"
                :key="incident.id"
                class="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1 rounded-lg border border-zinc-200 bg-white px-5 py-3 text-sm dark:border-zinc-800 dark:bg-zinc-900"
            >
                <span class="flex items-center gap-2">
                    <span
                        class="size-2 shrink-0 rounded-full"
                        :class="incident.resolved_at === null ? 'bg-red-600' : 'bg-zinc-400'"
                        aria-hidden="true"
                    />
                    <span class="font-medium">{{ incident.monitor }}</span>
                    <span class="text-zinc-600 dark:text-zinc-400">{{
                        incident.resolved_at === null ? 'is down' : 'was down'
                    }}</span>
                </span>
                <span class="text-zinc-600 tabular-nums dark:text-zinc-400">
                    <time :datetime="incident.started_at">{{ formatDateTime(incident.started_at) }}</time>
                    ·
                    <span :class="{ 'font-medium text-red-700 dark:text-red-400': incident.resolved_at === null }">
                        {{ incidentDuration(incident) }}
                    </span>
                </span>
            </li>
        </ol>
    </section>
</template>
