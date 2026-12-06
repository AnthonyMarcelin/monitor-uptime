<script setup lang="ts">
import { Head, Link, router } from '@inertiajs/vue3';
import { nextTick, ref } from 'vue';

import AppLayout from '../../layouts/AppLayout.vue';
import type { StatusPageRow } from '../../types/status-page';

defineOptions({ layout: AppLayout });

defineProps<{ pages: StatusPageRow[] }>();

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

    router.delete(`/status-pages/${id}`, {
        preserveScroll: true,
        onFinish: () => {
            deletingId.value = null;
            confirmingId.value = null;
        },
    });
}
</script>

<template>
    <Head title="Status pages" />

    <div class="flex items-center justify-between gap-4">
        <h1 class="flex items-baseline gap-2.5 text-2xl font-semibold tracking-tight">
            Status pages
            <span v-if="pages.length > 0" class="text-base font-normal text-zinc-500 tabular-nums">
                {{ pages.length }}
            </span>
        </h1>
        <Link v-if="pages.length > 0" href="/status-pages/create" class="btn btn-primary">Add status page</Link>
    </div>

    <p class="mt-1.5 text-sm text-zinc-600 dark:text-zinc-400">
        Public pages that show your clients the status of the monitors you pick.
    </p>

    <div class="mt-6 overflow-hidden rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
        <div v-if="pages.length === 0" class="flex flex-col items-center px-6 py-16 text-center">
            <h2 class="text-base font-semibold">No status pages yet</h2>
            <p class="mt-1.5 max-w-sm text-sm text-zinc-600 dark:text-zinc-400">
                Create one per client and share its link instead of answering “is it down?”.
            </p>
            <Link href="/status-pages/create" class="btn btn-primary mt-6">Add your first status page</Link>
        </div>

        <table v-else class="w-full table-fixed text-left text-sm">
            <thead class="bg-zinc-50 text-xs font-medium tracking-wide text-zinc-500 uppercase dark:bg-zinc-900/60">
                <tr>
                    <th scope="col" class="px-4 py-2.5">Page</th>
                    <th scope="col" class="hidden w-28 px-4 py-2.5 sm:table-cell">Monitors</th>
                    <th scope="col" class="hidden w-28 px-4 py-2.5 md:table-cell">Status</th>
                    <th scope="col" class="w-36 px-4 py-2.5 sm:w-44">
                        <span class="sr-only">Actions</span>
                    </th>
                </tr>
            </thead>
            <tbody>
                <tr
                    v-for="page in pages"
                    :key="page.id"
                    class="border-t border-zinc-200 transition-colors duration-150 hover:bg-zinc-50 dark:border-zinc-800 dark:hover:bg-zinc-800/50"
                >
                    <td class="px-4 py-3">
                        <div class="truncate font-medium">{{ page.name }}</div>
                        <div class="truncate font-mono text-[0.8125rem] text-zinc-600 dark:text-zinc-400">
                            /status/{{ page.slug }}
                        </div>
                    </td>
                    <td class="hidden px-4 py-3 text-zinc-600 tabular-nums sm:table-cell dark:text-zinc-400">
                        {{ page.monitors_count }}
                    </td>
                    <td class="hidden px-4 py-3 md:table-cell">
                        <span class="flex items-center gap-1.5">
                            <span
                                class="size-2 rounded-full"
                                :class="page.published ? 'bg-emerald-600' : 'bg-zinc-400'"
                                aria-hidden="true"
                            />
                            <span :class="page.published ? '' : 'text-zinc-600 dark:text-zinc-400'">
                                {{ page.published ? 'Published' : 'Hidden' }}
                            </span>
                        </span>
                    </td>
                    <td class="px-4 py-3 text-right">
                        <div
                            v-if="confirmingId === page.id"
                            class="flex flex-col items-end gap-1.5"
                            @keydown.esc="cancelDelete(page.id)"
                        >
                            <span class="text-xs text-zinc-700 sm:text-sm dark:text-zinc-300">Delete this page?</span>
                            <div class="flex gap-1.5">
                                <button
                                    :id="`cancel-delete-${page.id}`"
                                    type="button"
                                    class="btn btn-small btn-secondary"
                                    @click="cancelDelete(page.id)"
                                >
                                    Cancel
                                </button>
                                <button
                                    type="button"
                                    class="btn btn-small btn-danger"
                                    :disabled="deletingId === page.id"
                                    @click="confirmDelete(page.id)"
                                >
                                    {{ deletingId === page.id ? 'Deleting…' : 'Delete' }}
                                </button>
                            </div>
                        </div>

                        <div v-else class="flex justify-end gap-4">
                            <a
                                v-if="page.published"
                                :href="`/status/${page.slug}`"
                                target="_blank"
                                rel="noopener"
                                class="link"
                                >View<span class="sr-only"> {{ page.name }} (opens in a new tab)</span></a
                            >
                            <Link :href="`/status-pages/${page.id}/edit`" class="link">Edit</Link>
                            <button
                                :id="`delete-${page.id}`"
                                type="button"
                                class="link link-danger"
                                @click="askToDelete(page.id)"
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
