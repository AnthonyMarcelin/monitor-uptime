<script setup lang="ts">
import { Head, Link, router, usePoll } from '@inertiajs/vue3';
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';

import AppLogo from '../../components/AppLogo.vue';
import StatusBar from '../../components/StatusBar.vue';
import AppLayout from '../../layouts/AppLayout.vue';
import type { ListFilters, MonitorRow, Period } from '../../types/monitor';

defineOptions({ layout: AppLayout });

const props = defineProps<{ monitors: MonitorRow[]; filters: ListFilters }>();

usePoll(30_000, { only: ['monitors'] });

const now = ref(Date.now());
let clock: number | undefined;

onMounted(() => {
    clock = window.setInterval(() => (now.value = Date.now()), 30_000);
});

onUnmounted(() => window.clearInterval(clock));

function formatSince(iso: string): string {
    const minutes = Math.floor((now.value - new Date(iso).getTime()) / 60_000);

    if (minutes < 1) {
        return 'just now';
    }

    if (minutes < 60) {
        return `${minutes} min`;
    }

    const hours = Math.floor(minutes / 60);

    if (hours < 24) {
        return `${hours} h ${minutes % 60} min`;
    }

    return `${Math.floor(hours / 24)} d ${hours % 24} h`;
}

function statusLabel(monitor: MonitorRow): string {
    if (monitor.paused) {
        return 'Paused';
    }

    if (monitor.status === null || monitor.status_changed_at === null) {
        return 'Not checked yet';
    }

    const since = formatSince(monitor.status_changed_at);

    return monitor.status === 'up' ? `Up ${since}` : `Down ${since}`;
}

function statusDot(monitor: MonitorRow): string {
    if (monitor.paused) {
        return 'bg-amber-500';
    }

    if (monitor.status === 'up') {
        return 'bg-emerald-500';
    }

    if (monitor.status === 'down') {
        return 'bg-red-600';
    }

    return 'bg-zinc-400';
}

type State = 'down' | 'unknown' | 'up' | 'paused';
type Filter = 'all' | State;
type Sort = 'down_first' | 'name' | 'uptime';

const stateOrder: Record<State, number> = { down: 0, unknown: 1, up: 2, paused: 3 };

function stateOf(monitor: MonitorRow): State {
    if (monitor.paused) {
        return 'paused';
    }

    return monitor.status ?? 'unknown';
}

const search = ref('');
const filter = ref<Filter>('all');
const sort = ref<Sort>('down_first');

const counts = computed(() => {
    const result: Record<State, number> = { down: 0, unknown: 0, up: 0, paused: 0 };

    for (const monitor of props.monitors) {
        result[stateOf(monitor)]++;
    }

    return result;
});

const visibleMonitors = computed(() => {
    const query = search.value.trim().toLowerCase();

    const matching = props.monitors.filter((monitor) => {
        const matchesSearch = monitor.name.toLowerCase().includes(query) || monitor.url.toLowerCase().includes(query);
        const matchesFilter = filter.value === 'all' || stateOf(monitor) === filter.value;

        return matchesSearch && matchesFilter;
    });

    return matching.toSorted((a, b) => {
        if (sort.value === 'down_first') {
            const byState = stateOrder[stateOf(a)] - stateOrder[stateOf(b)];

            if (byState !== 0) {
                return byState;
            }
        }

        if (sort.value === 'uptime') {
            const byUptime = (a.uptime ?? Infinity) - (b.uptime ?? Infinity);

            if (byUptime !== 0 && !Number.isNaN(byUptime)) {
                return byUptime;
            }
        }

        return a.name.localeCompare(b.name);
    });
});

const period = ref<Period>(props.filters.period);
const from = ref(props.filters.from ?? '');
const to = ref(props.filters.to ?? '');
const today = new Date().toISOString().slice(0, 10);

watch(
    () => props.filters,
    (filters) => {
        period.value = filters.period;
        from.value = filters.from ?? '';
        to.value = filters.to ?? '';
    },
);

const canApplyRange = computed(() => from.value !== '' && to.value !== '' && from.value <= to.value);

function visit(data: Record<string, string>) {
    router.get('/monitors', data, {
        preserveState: true,
        preserveScroll: true,
        replace: true,
        only: ['monitors', 'filters'],
    });
}

function changePeriod() {
    if (period.value === 'custom') {
        return;
    }

    visit(period.value === '24h' ? {} : { period: period.value });
}

function applyRange() {
    visit({ period: 'custom', from: from.value, to: to.value });
}

function formatDay(iso: string): string {
    return new Date(`${iso}T00:00:00Z`).toLocaleDateString([], { month: 'short', day: 'numeric', timeZone: 'UTC' });
}

const periodLabel = computed(() => {
    const { period, from, to } = props.filters;

    if (period === 'custom' && from !== null && to !== null) {
        return from === to ? formatDay(from) : `${formatDay(from)} – ${formatDay(to)}`;
    }

    const labels: Record<Exclude<Period, 'custom'>, string> = {
        '24h': 'Last 24 h',
        '7d': 'Last 7 days',
        '30d': 'Last 30 days',
    };

    return labels[period === 'custom' ? '24h' : period];
});

function clearFilters() {
    search.value = '';
    filter.value = 'all';
}

function formatInterval(seconds: number): string {
    if (seconds % 3600 === 0) {
        return `Every ${seconds / 3600} h`;
    }

    if (seconds % 60 === 0) {
        return `Every ${seconds / 60} min`;
    }

    return `Every ${seconds} s`;
}

const confirmingId = ref<number | null>(null);
const deletingId = ref<number | null>(null);

async function askToDelete(id: number) {
    confirmingId.value = id;
    await nextTick();
    document.getElementById(`cancel-delete-${id}`)?.focus();
}

async function cancelDelete(id: number) {
    confirmingId.value = null;
    await nextTick();
    document.getElementById(`delete-${id}`)?.focus();
}

function confirmDelete(id: number) {
    deletingId.value = id;

    router.delete(`/monitors/${id}`, {
        preserveScroll: true,
        onFinish: () => {
            deletingId.value = null;
            confirmingId.value = null;
        },
    });
}
</script>

<template>
    <Head title="Monitors" />

    <div class="flex items-center justify-between gap-4">
        <h1 class="flex items-baseline gap-2.5 text-2xl font-semibold tracking-tight">
            Monitors
            <span v-if="monitors.length > 0" class="text-base font-normal text-zinc-500 tabular-nums">
                {{ monitors.length }}
            </span>
        </h1>
        <Link v-if="monitors.length > 0" href="/monitors/create" class="btn btn-primary">Add monitor</Link>
    </div>

    <div v-if="monitors.length > 0" class="mt-6 flex flex-col gap-4 lg:flex-row lg:items-center lg:justify-between">
        <p class="flex flex-wrap items-center gap-x-4 gap-y-1 text-sm text-zinc-600 tabular-nums dark:text-zinc-400">
            <span class="flex items-center gap-1.5">
                <span class="size-2 rounded-full bg-emerald-500" aria-hidden="true" />{{ counts.up }} up
            </span>
            <span
                class="flex items-center gap-1.5"
                :class="{ 'font-medium text-red-700 dark:text-red-400': counts.down > 0 }"
            >
                <span class="size-2 rounded-full bg-red-600" aria-hidden="true" />{{ counts.down }} down
            </span>
            <span class="flex items-center gap-1.5">
                <span class="size-2 rounded-full bg-amber-500" aria-hidden="true" />{{ counts.paused }} paused
            </span>
            <span v-if="counts.unknown > 0" class="flex items-center gap-1.5">
                <span class="size-2 rounded-full bg-zinc-400" aria-hidden="true" />{{ counts.unknown }} not checked
            </span>
        </p>

        <div class="flex flex-col gap-2 sm:flex-row">
            <label for="search" class="sr-only">Search monitors</label>
            <input
                id="search"
                v-model="search"
                type="search"
                placeholder="Search name or URL"
                autocomplete="off"
                class="field mt-0 h-9 sm:w-64"
            />

            <label for="filter" class="sr-only">Filter by status</label>
            <select id="filter" v-model="filter" class="field mt-0 h-9 sm:w-36">
                <option value="all">All statuses</option>
                <option value="up">Up</option>
                <option value="down">Down</option>
                <option value="paused">Paused</option>
                <option value="unknown">Not checked</option>
            </select>

            <label for="sort" class="sr-only">Sort by</label>
            <select id="sort" v-model="sort" class="field mt-0 h-9 sm:w-40">
                <option value="down_first">Down first</option>
                <option value="name">Name</option>
                <option value="uptime">Lowest uptime</option>
            </select>

            <label for="period" class="sr-only">Period</label>
            <select id="period" v-model="period" class="field mt-0 h-9 sm:w-40" @change="changePeriod">
                <option value="24h">Last 24 hours</option>
                <option value="7d">Last 7 days</option>
                <option value="30d">Last 30 days</option>
                <option value="custom">Custom range</option>
            </select>
        </div>
    </div>

    <form
        v-if="monitors.length > 0 && period === 'custom'"
        class="mt-3 flex flex-wrap items-center justify-end gap-2 text-sm text-zinc-600 dark:text-zinc-400"
        @submit.prevent="applyRange"
    >
        <label for="from">From</label>
        <input id="from" v-model="from" type="date" :max="to || today" class="field mt-0 h-9 w-auto" />
        <label for="to">to</label>
        <input id="to" v-model="to" type="date" :min="from" :max="today" class="field mt-0 h-9 w-auto" />
        <button type="submit" class="btn btn-secondary" :disabled="!canApplyRange">Apply</button>
    </form>

    <div class="mt-4 overflow-hidden rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
        <div v-if="monitors.length === 0" class="flex flex-col items-center px-6 py-16 text-center">
            <AppLogo class="size-8 text-emerald-600 dark:text-emerald-400" />
            <h2 class="mt-4 text-base font-semibold">No monitors yet</h2>
            <p class="mt-1.5 max-w-sm text-sm text-zinc-600 dark:text-zinc-400">
                Add a URL and monitor-uptime will check it on the interval you choose.
            </p>
            <Link href="/monitors/create" class="btn btn-primary mt-6">Add your first monitor</Link>
        </div>

        <div v-else-if="visibleMonitors.length === 0" class="flex flex-col items-center px-6 py-12 text-center">
            <h2 class="text-base font-semibold">No monitors match</h2>
            <p class="mt-1.5 text-sm text-zinc-600 dark:text-zinc-400">Try another search or status.</p>
            <button type="button" class="btn btn-secondary mt-5" @click="clearFilters">Clear filters</button>
        </div>

        <table v-else class="w-full table-fixed text-left text-sm">
            <thead class="bg-zinc-50 text-xs font-medium tracking-wide text-zinc-500 uppercase dark:bg-zinc-900/60">
                <tr>
                    <th scope="col" class="w-12 px-4 py-2.5 sm:w-44">
                        <span class="sr-only sm:not-sr-only">Status</span>
                    </th>
                    <th scope="col" class="px-4 py-2.5">Monitor</th>
                    <th scope="col" class="hidden w-56 px-4 py-2.5 md:table-cell">{{ periodLabel }}</th>
                    <th scope="col" class="hidden w-32 px-4 py-2.5 lg:table-cell">Interval</th>
                    <th scope="col" class="w-36 px-4 py-2.5 sm:w-48">
                        <span class="sr-only">Actions</span>
                    </th>
                </tr>
            </thead>
            <tbody>
                <tr
                    v-for="monitor in visibleMonitors"
                    :key="monitor.id"
                    class="border-t border-zinc-200 transition-colors duration-150 hover:bg-zinc-50 dark:border-zinc-800 dark:hover:bg-zinc-800/50"
                >
                    <td class="px-4 py-3">
                        <span
                            class="flex items-center gap-2"
                            :class="
                                monitor.status === 'down' && !monitor.paused
                                    ? 'font-medium text-red-700 dark:text-red-400'
                                    : 'text-zinc-600 dark:text-zinc-400'
                            "
                        >
                            <span class="size-2 shrink-0 rounded-full" :class="statusDot(monitor)" aria-hidden="true" />
                            <span class="sr-only tabular-nums sm:not-sr-only">{{ statusLabel(monitor) }}</span>
                        </span>
                    </td>
                    <td class="px-4 py-3">
                        <div class="truncate font-medium">{{ monitor.name }}</div>
                        <div
                            class="truncate font-mono text-[0.8125rem] text-zinc-600 dark:text-zinc-400"
                            :title="monitor.url"
                        >
                            {{ monitor.url }}
                        </div>
                    </td>
                    <td class="hidden px-4 py-3 md:table-cell">
                        <StatusBar :bars="monitor.bars" :uptime="monitor.uptime" :label="periodLabel" />
                    </td>
                    <td class="hidden px-4 py-3 text-zinc-600 lg:table-cell dark:text-zinc-400">
                        {{ formatInterval(monitor.interval_seconds) }}
                    </td>
                    <td class="px-4 py-3 text-right">
                        <div
                            v-if="confirmingId === monitor.id"
                            class="flex flex-col items-end gap-1.5"
                            @keydown.esc="cancelDelete(monitor.id)"
                        >
                            <span class="text-xs text-zinc-700 sm:text-sm dark:text-zinc-300"
                                >Delete this monitor?</span
                            >
                            <div class="flex gap-1.5">
                                <button
                                    :id="`cancel-delete-${monitor.id}`"
                                    type="button"
                                    class="btn btn-small btn-secondary"
                                    @click="cancelDelete(monitor.id)"
                                >
                                    Cancel
                                </button>
                                <button
                                    type="button"
                                    class="btn btn-small btn-danger"
                                    :disabled="deletingId === monitor.id"
                                    @click="confirmDelete(monitor.id)"
                                >
                                    {{ deletingId === monitor.id ? 'Deleting…' : 'Delete' }}
                                </button>
                            </div>
                        </div>

                        <div v-else class="flex justify-end gap-4">
                            <Link :href="`/monitors/${monitor.id}/edit`" class="link">Edit</Link>
                            <button
                                :id="`delete-${monitor.id}`"
                                type="button"
                                class="link link-danger"
                                @click="askToDelete(monitor.id)"
                            >
                                Delete
                            </button>
                        </div>
                    </td>
                </tr>
            </tbody>
        </table>
    </div>
</template>

<style scoped>
@reference '../../../css/app.css';

.link {
    @apply cursor-pointer rounded-sm text-sm font-medium text-zinc-700 transition-colors duration-150 hover:text-zinc-950 dark:text-zinc-300 dark:hover:text-white;
    @apply focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-600;
}

.link-danger {
    @apply text-red-700 hover:text-red-800 dark:text-red-400 dark:hover:text-red-300;
}
</style>
