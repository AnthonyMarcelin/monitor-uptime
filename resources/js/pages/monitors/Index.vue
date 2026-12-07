<script setup lang="ts">
import { Head, Link, router, usePoll } from '@inertiajs/vue3';
import { computed, nextTick, ref, watch } from 'vue';

import AppLogo from '../../components/AppLogo.vue';
import MonitorStatus from '../../components/MonitorStatus.vue';
import StatusBar from '../../components/StatusBar.vue';
import { useNow } from '../../composables/useNow';
import AppLayout from '../../layouts/AppLayout.vue';
import { formatDateTime, formatDuration, formatInterval, formatUptime } from '../../lib/format';
import { monitorTarget } from '../../lib/monitor';
import type { LatestIncident, ListFilters, MonitorRow, Overview, Period } from '../../types/monitor';
import type { MonitorGroup } from '../../types/monitor-group';

defineOptions({ layout: AppLayout });

const props = defineProps<{
    monitors: MonitorRow[];
    overview: Overview;
    latest_incidents: LatestIncident[];
    groups: MonitorGroup[];
    filters: ListFilters;
}>();

usePoll(30_000, { only: ['monitors', 'overview', 'latest_incidents'] });

const now = useNow(30_000);

type State = 'down' | 'unknown' | 'up' | 'paused';
type Filter = 'all' | State;
type Sort = 'down_first' | 'name' | 'uptime';
type GroupFilter = 'all' | 'none' | number;

type Section = {
    key: string;
    title: string | null;
    monitors: MonitorRow[];
};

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
const groupFilter = ref<GroupFilter>('all');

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
        const matchesSearch =
            monitor.name.toLowerCase().includes(query) ||
            (monitorTarget(monitor)?.toLowerCase().includes(query) ?? false);
        const matchesFilter = filter.value === 'all' || stateOf(monitor) === filter.value;
        const matchesGroup =
            groupFilter.value === 'all' ||
            (groupFilter.value === 'none' ? monitor.group_id === null : monitor.group_id === groupFilter.value);

        return matchesSearch && matchesFilter && matchesGroup;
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

const sections = computed<Section[]>(() => {
    if (groupFilter.value !== 'all' || props.groups.length === 0) {
        return [{ key: 'all', title: null, monitors: visibleMonitors.value }];
    }

    const grouped: Section[] = props.groups.map((group) => ({
        key: `group-${group.id}`,
        title: group.name,
        monitors: visibleMonitors.value.filter((monitor) => monitor.group_id === group.id),
    }));
    grouped.push({
        key: 'none',
        title: 'No group',
        monitors: visibleMonitors.value.filter((monitor) => monitor.group_id === null),
    });

    return grouped.filter((section) => section.monitors.length > 0);
});

type BulkAction = 'pause' | 'resume' | 'move' | 'delete';

const selected = ref<number[]>([]);
const moveTo = ref<number | null>(null);
const confirmingBulkDelete = ref(false);
const bulkProcessing = ref(false);

const selectedVisible = computed(() =>
    visibleMonitors.value.filter((monitor) => selected.value.includes(monitor.id)).map((monitor) => monitor.id),
);
const allSelected = computed(
    () => visibleMonitors.value.length > 0 && selectedVisible.value.length === visibleMonitors.value.length,
);
const someSelected = computed(() => selectedVisible.value.length > 0 && !allSelected.value);
const selectionLabel = computed(() => {
    const count = selectedVisible.value.length;

    return count === 1 ? '1 monitor' : `${count} monitors`;
});

function toggleAll() {
    selected.value = allSelected.value ? [] : visibleMonitors.value.map((monitor) => monitor.id);
}

function clearSelection() {
    selected.value = [];
    confirmingBulkDelete.value = false;
}

function runBulk(action: BulkAction, extra: { group_id?: number | null } = {}) {
    bulkProcessing.value = true;

    router.post(
        '/monitors/bulk',
        { action, monitor_ids: selectedVisible.value, ...extra },
        {
            preserveScroll: true,
            onSuccess: clearSelection,
            onFinish: () => {
                bulkProcessing.value = false;
            },
        },
    );
}

async function askBulkDelete() {
    confirmingBulkDelete.value = true;
    await nextTick();
    document.getElementById('cancel-bulk-delete')?.focus();
}

async function cancelBulkDelete() {
    confirmingBulkDelete.value = false;
    await nextTick();
    document.getElementById('bulk-delete')?.focus();
}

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
        only: ['monitors', 'overview', 'filters'],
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

const overviewDetail = computed(() => {
    const { incidents, downtime_seconds } = props.overview;
    const count = incidents === 1 ? '1 incident' : `${incidents} incidents`;
    const downtime = downtime_seconds === 0 ? 'no downtime' : `${formatDuration(downtime_seconds * 1000)} down`;

    return `${count}, ${downtime}`;
});

function incidentDuration(incident: LatestIncident): string {
    const end = incident.resolved_at === null ? now.value : new Date(incident.resolved_at).getTime();

    return formatDuration(end - new Date(incident.started_at).getTime());
}

function clearFilters() {
    search.value = '';
    filter.value = 'all';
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

    <aside v-if="monitors.length > 0" aria-label="Overview" class="mt-6 grid gap-4 md:grid-cols-[15rem_minmax(0,1fr)]">
        <section class="rounded-lg border border-zinc-200 bg-white px-5 py-4 dark:border-zinc-800 dark:bg-zinc-900">
            <h2 class="text-sm text-zinc-600 dark:text-zinc-400">Overall uptime, {{ periodLabel.toLowerCase() }}</h2>
            <p class="mt-1 text-3xl font-semibold tracking-tight tabular-nums">{{ formatUptime(overview.uptime) }}</p>
            <p class="mt-1 text-sm text-zinc-600 dark:text-zinc-400">{{ overviewDetail }}</p>
        </section>

        <section class="rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
            <h2 class="px-5 pt-4 text-sm text-zinc-600 dark:text-zinc-400">Latest incidents</h2>
            <p v-if="latest_incidents.length === 0" class="px-5 pt-2 pb-4 text-sm text-zinc-600 dark:text-zinc-400">
                No incidents recorded.
            </p>
            <ul v-else class="mt-2 max-h-44 overflow-y-auto pb-2">
                <li
                    v-for="incident in latest_incidents"
                    :key="incident.id"
                    class="grid grid-cols-[minmax(0,10rem)_minmax(0,1fr)_auto] items-baseline gap-3 px-5 py-1.5 text-sm"
                >
                    <Link
                        :href="`/monitors/${incident.monitor.id}`"
                        class="truncate rounded-sm font-medium hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-600"
                    >
                        {{ incident.monitor.name }}
                    </Link>
                    <span class="truncate text-zinc-600 dark:text-zinc-400" :title="incident.cause ?? ''">
                        {{ incident.cause ?? 'Unknown cause' }}
                    </span>
                    <span
                        v-if="incident.resolved_at === null"
                        class="font-medium whitespace-nowrap text-red-700 tabular-nums dark:text-red-400"
                    >
                        Ongoing, {{ incidentDuration(incident) }}
                    </span>
                    <span v-else class="whitespace-nowrap text-zinc-600 tabular-nums dark:text-zinc-400">
                        {{ formatDateTime(incident.started_at) }}, {{ incidentDuration(incident) }}
                    </span>
                </li>
            </ul>
        </section>
    </aside>

    <div v-if="monitors.length > 0" class="mt-6 flex flex-col gap-4 xl:flex-row xl:items-center xl:justify-between">
        <p
            class="flex shrink-0 flex-wrap items-center gap-x-4 gap-y-1 text-sm whitespace-nowrap text-zinc-600 tabular-nums dark:text-zinc-400"
        >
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

        <div class="flex flex-col gap-2 sm:flex-row sm:flex-wrap xl:flex-nowrap">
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

            <template v-if="groups.length > 0">
                <label for="group" class="sr-only">Filter by group</label>
                <select id="group" v-model="groupFilter" class="field mt-0 h-9 sm:w-40">
                    <option value="all">All groups</option>
                    <option v-for="group in groups" :key="group.id" :value="group.id">{{ group.name }}</option>
                    <option value="none">No group</option>
                </select>
            </template>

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
                    <th scope="col" class="w-10 py-2.5 pr-0 pl-4">
                        <input
                            type="checkbox"
                            class="checkbox"
                            :checked="allSelected"
                            :indeterminate="someSelected"
                            aria-label="Select all visible monitors"
                            @change="toggleAll"
                        />
                    </th>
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
            <tbody v-for="section in sections" :key="section.key">
                <tr
                    v-if="section.title"
                    class="border-t border-zinc-200 bg-zinc-50/60 dark:border-zinc-800 dark:bg-zinc-900/60"
                >
                    <th scope="colgroup" colspan="6" class="px-4 pt-4 pb-2 text-left text-sm font-semibold">
                        {{ section.title }}
                        <span class="ml-1.5 font-normal text-zinc-500 tabular-nums">{{ section.monitors.length }}</span>
                    </th>
                </tr>
                <tr
                    v-for="monitor in section.monitors"
                    :key="monitor.id"
                    class="border-t border-zinc-200 transition-colors duration-150 dark:border-zinc-800"
                    :class="
                        selected.includes(monitor.id)
                            ? 'bg-emerald-50 dark:bg-emerald-950/30'
                            : 'hover:bg-zinc-50 dark:hover:bg-zinc-800/50'
                    "
                >
                    <td class="py-3 pr-0 pl-4">
                        <input
                            v-model="selected"
                            type="checkbox"
                            class="checkbox"
                            :value="monitor.id"
                            :aria-label="`Select ${monitor.name}`"
                        />
                    </td>
                    <td class="px-4 py-3">
                        <MonitorStatus
                            :monitor="monitor"
                            :now="now"
                            :maintenance-until="monitor.maintenance_until"
                            label-class="sr-only sm:not-sr-only"
                        />
                    </td>
                    <td class="px-4 py-3">
                        <Link
                            :href="`/monitors/${monitor.id}`"
                            class="block truncate rounded-sm font-medium hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-600"
                        >
                            {{ monitor.name }}
                        </Link>
                        <div
                            v-if="monitorTarget(monitor)"
                            class="truncate font-mono text-[0.8125rem] text-zinc-600 dark:text-zinc-400"
                            :title="monitorTarget(monitor) ?? undefined"
                        >
                            {{ monitorTarget(monitor) }}
                        </div>
                        <div v-else class="truncate text-[0.8125rem] text-zinc-600 dark:text-zinc-400">Heartbeat</div>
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

    <div
        v-if="selectedVisible.length > 0"
        role="region"
        aria-label="Bulk actions"
        class="sticky bottom-4 z-10 mt-4 flex flex-wrap items-center gap-x-4 gap-y-3 rounded-lg border border-zinc-200 bg-white px-4 py-3 shadow-lg dark:border-zinc-700 dark:bg-zinc-900"
    >
        <p class="text-sm font-medium tabular-nums">{{ selectionLabel }} selected</p>

        <div
            v-if="confirmingBulkDelete"
            class="flex flex-wrap items-center gap-2 sm:ml-auto"
            @keydown.esc="cancelBulkDelete"
        >
            <span class="text-sm text-zinc-700 dark:text-zinc-300">
                Delete {{ selectionLabel }}? Checks and incidents are deleted too.
            </span>
            <button id="cancel-bulk-delete" type="button" class="btn btn-small btn-secondary" @click="cancelBulkDelete">
                Cancel
            </button>
            <button
                type="button"
                class="btn btn-small btn-danger"
                :disabled="bulkProcessing"
                @click="runBulk('delete')"
            >
                {{ bulkProcessing ? 'Deleting…' : 'Delete' }}
            </button>
        </div>

        <div v-else class="flex flex-wrap items-center gap-2 sm:ml-auto">
            <button
                type="button"
                class="btn btn-small btn-secondary"
                :disabled="bulkProcessing"
                @click="runBulk('pause')"
            >
                Pause
            </button>
            <button
                type="button"
                class="btn btn-small btn-secondary"
                :disabled="bulkProcessing"
                @click="runBulk('resume')"
            >
                Resume
            </button>

            <template v-if="groups.length > 0">
                <span class="mx-1 hidden h-5 w-px bg-zinc-200 sm:block dark:bg-zinc-700" aria-hidden="true" />

                <label for="move-to" class="sr-only">Move to group</label>
                <select id="move-to" v-model="moveTo" class="field mt-0 h-8 w-auto py-0 pr-8 text-sm">
                    <option :value="null">No group</option>
                    <option v-for="group in groups" :key="group.id" :value="group.id">{{ group.name }}</option>
                </select>
                <button
                    type="button"
                    class="btn btn-small btn-secondary"
                    :disabled="bulkProcessing"
                    @click="runBulk('move', { group_id: moveTo })"
                >
                    Move
                </button>
            </template>

            <span class="mx-1 hidden h-5 w-px bg-zinc-200 sm:block dark:bg-zinc-700" aria-hidden="true" />

            <button id="bulk-delete" type="button" class="btn btn-small btn-danger" @click="askBulkDelete">
                Delete
            </button>
            <button type="button" class="link ml-2" @click="clearSelection">Clear</button>
        </div>
    </div>
</template>

<style scoped>
@reference '../../../css/app.css';

.checkbox {
    @apply size-4 cursor-pointer rounded-sm accent-emerald-600 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-600 dark:accent-emerald-500;
}

.link {
    @apply cursor-pointer rounded-sm text-sm font-medium text-zinc-700 transition-colors duration-150 hover:text-zinc-950 dark:text-zinc-300 dark:hover:text-white;
    @apply focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-600;
}

.link-danger {
    @apply text-red-700 hover:text-red-800 dark:text-red-400 dark:hover:text-red-300;
}
</style>
