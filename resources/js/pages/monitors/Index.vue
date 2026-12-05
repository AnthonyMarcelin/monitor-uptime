<script setup lang="ts">
import { Head, Link, router } from '@inertiajs/vue3';
import { nextTick, ref } from 'vue';

import AppLogo from '../../components/AppLogo.vue';
import AppLayout from '../../layouts/AppLayout.vue';

type Monitor = {
    id: number;
    name: string;
    url: string;
    interval_seconds: number;
    status_code_min: number;
    status_code_max: number;
};

defineOptions({ layout: AppLayout });

defineProps<{ monitors: Monitor[] }>();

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
        <Link v-if="monitors.length > 0" href="/monitors/create" class="btn-primary">Add monitor</Link>
    </div>

    <div class="mt-6 overflow-hidden rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
        <div v-if="monitors.length === 0" class="flex flex-col items-center px-6 py-16 text-center">
            <AppLogo class="size-8 text-emerald-600 dark:text-emerald-400" />
            <h2 class="mt-4 text-base font-semibold">No monitors yet</h2>
            <p class="mt-1.5 max-w-sm text-sm text-zinc-600 dark:text-zinc-400">
                Add a URL and monitor-uptime will check it on the interval you choose.
            </p>
            <Link href="/monitors/create" class="btn-primary mt-6">Add your first monitor</Link>
        </div>

        <table v-else class="w-full table-fixed text-left text-sm">
            <thead class="bg-zinc-50 text-xs font-medium tracking-wide text-zinc-500 uppercase dark:bg-zinc-900/60">
                <tr>
                    <th scope="col" class="w-12 px-4 py-2.5 sm:w-44">
                        <span class="sr-only sm:not-sr-only">Status</span>
                    </th>
                    <th scope="col" class="px-4 py-2.5">Monitor</th>
                    <th scope="col" class="hidden w-36 px-4 py-2.5 sm:table-cell">Interval</th>
                    <th scope="col" class="hidden w-36 px-4 py-2.5 sm:table-cell">Expected</th>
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
                        <span class="flex items-center gap-2 text-zinc-600 dark:text-zinc-400">
                            <span class="size-2 shrink-0 rounded-full bg-zinc-400" aria-hidden="true" />
                            <span class="sr-only sm:not-sr-only">Not checked yet</span>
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
                    <td class="hidden px-4 py-3 text-zinc-600 sm:table-cell dark:text-zinc-400">
                        {{ formatInterval(monitor.interval_seconds) }}
                    </td>
                    <td
                        class="hidden px-4 py-3 font-mono text-[0.8125rem] text-zinc-600 sm:table-cell dark:text-zinc-400"
                    >
                        {{ monitor.status_code_min }} to {{ monitor.status_code_max }}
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
                                    class="btn-small btn-secondary"
                                    @click="cancelDelete(monitor.id)"
                                >
                                    Cancel
                                </button>
                                <button
                                    type="button"
                                    class="btn-small btn-danger"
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

.btn-primary {
    @apply inline-flex h-9 items-center justify-center rounded-md bg-emerald-700 px-3.5 text-sm font-medium text-white shadow-sm shadow-emerald-950/20 transition-colors duration-150;
    @apply hover:bg-emerald-800 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-600 active:bg-emerald-900;
    @apply dark:bg-emerald-600 dark:hover:bg-emerald-500 dark:active:bg-emerald-700;
}

.link {
    @apply cursor-pointer rounded-sm text-sm font-medium text-zinc-700 transition-colors duration-150 hover:text-zinc-950 dark:text-zinc-300 dark:hover:text-white;
    @apply focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-600;
}

.link-danger {
    @apply text-red-700 hover:text-red-800 dark:text-red-400 dark:hover:text-red-300;
}

.btn-small {
    @apply inline-flex h-7 cursor-pointer items-center rounded-md px-2.5 text-xs font-medium transition-colors duration-150 sm:text-sm;
    @apply focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-600 disabled:cursor-wait disabled:opacity-60;
}

.btn-secondary {
    @apply border border-zinc-300 bg-white text-zinc-800 hover:bg-zinc-50 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-200 dark:hover:bg-zinc-800;
}

.btn-danger {
    @apply bg-red-600 text-white hover:bg-red-700;
}
</style>
