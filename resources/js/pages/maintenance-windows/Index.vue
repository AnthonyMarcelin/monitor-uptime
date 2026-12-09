<script setup lang="ts">
import { Head, Link, router } from '@inertiajs/vue3';
import { nextTick, ref } from 'vue';

import AppLayout from '../../layouts/AppLayout.vue';
import { formatTimeOrDateTime } from '../../lib/format';
import { describeSchedule, formatMinutes } from '../../lib/maintenance';
import type { MaintenanceWindowRow } from '../../types/maintenance-window';

defineOptions({ layout: AppLayout });

defineProps<{ windows: MaintenanceWindowRow[] }>();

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

    router.delete(`/maintenance-windows/${id}`, {
        preserveScroll: true,
        onFinish: () => {
            deletingId.value = null;
            confirmingId.value = null;
        },
    });
}
</script>

<template>
    <Head title="Maintenance" />

    <div class="flex items-center justify-between gap-4">
        <h1 class="flex items-baseline gap-2.5 text-2xl font-semibold tracking-tight">
            Maintenance
            <span v-if="windows.length > 0" class="text-base font-normal text-zinc-500 tabular-nums">
                {{ windows.length }}
            </span>
        </h1>
        <Link v-if="windows.length > 0" href="/maintenance-windows/create" class="btn btn-primary">Add window</Link>
    </div>

    <p class="mt-1.5 text-sm text-zinc-600 dark:text-zinc-400">
        Planned periods when monitors are not checked, so updates and restarts raise no incident.
    </p>

    <div class="mt-6 overflow-hidden rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
        <div v-if="windows.length === 0" class="flex flex-col items-center px-6 py-16 text-center">
            <h2 class="text-base font-semibold">No maintenance windows yet</h2>
            <p class="mt-1.5 max-w-sm text-sm text-zinc-600 dark:text-zinc-400">
                Add one for your weekly updates and the monitors you pick stay quiet while you work.
            </p>
            <Link href="/maintenance-windows/create" class="btn btn-primary mt-6">Add your first window</Link>
        </div>

        <table v-else class="w-full table-fixed text-left text-sm">
            <thead class="bg-zinc-50 text-xs font-medium tracking-wide text-zinc-500 uppercase dark:bg-zinc-900/60">
                <tr>
                    <th scope="col" class="px-4 py-2.5">Window</th>
                    <th scope="col" class="hidden w-28 px-4 py-2.5 sm:table-cell">Duration</th>
                    <th scope="col" class="hidden w-24 px-4 py-2.5 sm:table-cell">Monitors</th>
                    <th scope="col" class="hidden w-40 px-4 py-2.5 md:table-cell">Status</th>
                    <th scope="col" class="w-36 px-4 py-2.5 sm:w-44">
                        <span class="sr-only">Actions</span>
                    </th>
                </tr>
            </thead>
            <tbody>
                <tr
                    v-for="window in windows"
                    :key="window.id"
                    class="border-t border-zinc-200 transition-colors duration-150 hover:bg-zinc-50 dark:border-zinc-800 dark:hover:bg-zinc-800/50"
                >
                    <td class="px-4 py-3">
                        <div class="truncate font-medium">{{ window.name }}</div>
                        <div class="truncate text-[0.8125rem] text-zinc-600 dark:text-zinc-400">
                            {{ describeSchedule(window) }} <span class="text-zinc-500">{{ window.timezone }}</span>
                        </div>
                    </td>
                    <td class="hidden px-4 py-3 text-zinc-600 tabular-nums sm:table-cell dark:text-zinc-400">
                        {{ formatMinutes(window.duration_minutes) }}
                    </td>
                    <td class="hidden px-4 py-3 text-zinc-600 tabular-nums sm:table-cell dark:text-zinc-400">
                        {{ window.monitors_count }}
                    </td>
                    <td class="hidden px-4 py-3 md:table-cell">
                        <span class="flex items-center gap-1.5">
                            <span
                                class="size-2 shrink-0 rounded-full"
                                :class="window.active_until ? 'bg-sky-500' : 'bg-zinc-400'"
                                aria-hidden="true"
                            />
                            <span
                                v-if="window.active_until"
                                class="font-medium text-sky-700 tabular-nums dark:text-sky-400"
                            >
                                Until {{ formatTimeOrDateTime(window.active_until) }}
                            </span>
                            <span v-else class="text-zinc-600 dark:text-zinc-400">Scheduled</span>
                        </span>
                    </td>
                    <td class="px-4 py-3 text-right">
                        <div
                            v-if="confirmingId === window.id"
                            class="flex flex-col items-end gap-1.5"
                            @keydown.esc="cancelDelete(window.id)"
                        >
                            <span class="text-xs text-zinc-700 sm:text-sm dark:text-zinc-300">Delete this window?</span>
                            <div class="flex gap-1.5">
                                <button
                                    :id="`cancel-delete-${window.id}`"
                                    type="button"
                                    class="btn btn-small btn-secondary"
                                    @click="cancelDelete(window.id)"
                                >
                                    Cancel
                                </button>
                                <button
                                    type="button"
                                    class="btn btn-small btn-danger"
                                    :disabled="deletingId === window.id"
                                    @click="confirmDelete(window.id)"
                                >
                                    {{ deletingId === window.id ? 'Deleting…' : 'Delete' }}
                                </button>
                            </div>
                        </div>

                        <div v-else class="flex justify-end gap-4">
                            <Link :href="`/maintenance-windows/${window.id}/edit`" class="link">Edit</Link>
                            <button
                                :id="`delete-${window.id}`"
                                type="button"
                                class="link link-danger"
                                @click="askToDelete(window.id)"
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
