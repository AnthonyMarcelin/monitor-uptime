<script setup lang="ts">
import { Head, Link, router, usePoll } from '@inertiajs/vue3';
import { nextTick, onMounted, onUnmounted, ref } from 'vue';

import AppLogo from '../../components/AppLogo.vue';
import StatusBar from '../../components/StatusBar.vue';
import AppLayout from '../../layouts/AppLayout.vue';
import type { MonitorRow } from '../../types/monitor';

defineOptions({ layout: AppLayout });

defineProps<{ monitors: MonitorRow[] }>();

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

    <div class="mt-6 overflow-hidden rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
        <div v-if="monitors.length === 0" class="flex flex-col items-center px-6 py-16 text-center">
            <AppLogo class="size-8 text-emerald-600 dark:text-emerald-400" />
            <h2 class="mt-4 text-base font-semibold">No monitors yet</h2>
            <p class="mt-1.5 max-w-sm text-sm text-zinc-600 dark:text-zinc-400">
                Add a URL and monitor-uptime will check it on the interval you choose.
            </p>
            <Link href="/monitors/create" class="btn btn-primary mt-6">Add your first monitor</Link>
        </div>

        <table v-else class="w-full table-fixed text-left text-sm">
            <thead class="bg-zinc-50 text-xs font-medium tracking-wide text-zinc-500 uppercase dark:bg-zinc-900/60">
                <tr>
                    <th scope="col" class="w-12 px-4 py-2.5 sm:w-44">
                        <span class="sr-only sm:not-sr-only">Status</span>
                    </th>
                    <th scope="col" class="px-4 py-2.5">Monitor</th>
                    <th scope="col" class="hidden w-56 px-4 py-2.5 md:table-cell">Last 24 h</th>
                    <th scope="col" class="hidden w-32 px-4 py-2.5 lg:table-cell">Interval</th>
                    <th scope="col" class="w-36 px-4 py-2.5 sm:w-48">
                        <span class="sr-only">Actions</span>
                    </th>
                </tr>
            </thead>
            <tbody>
                <tr
                    v-for="monitor in monitors"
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
                        <StatusBar :bars="monitor.bars" :uptime="monitor.uptime_24h" />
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
