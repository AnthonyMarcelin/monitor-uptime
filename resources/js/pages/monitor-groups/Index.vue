<script setup lang="ts">
import { Head, router, useForm } from '@inertiajs/vue3';
import { nextTick, ref } from 'vue';

import AppLayout from '../../layouts/AppLayout.vue';
import type { MonitorGroup, MonitorGroupRow } from '../../types/monitor-group';

defineOptions({ layout: AppLayout });

defineProps<{ groups: MonitorGroupRow[] }>();

const createForm = useForm({ name: '' });

function createGroup() {
    createForm.post('/monitor-groups', {
        preserveScroll: true,
        onSuccess: () => createForm.reset(),
    });
}

const editingId = ref<number | null>(null);
const renameForm = useForm({ name: '' });

async function startRename(group: MonitorGroup) {
    renameForm.clearErrors();
    renameForm.name = group.name;
    editingId.value = group.id;
    await nextTick();
    document.getElementById(`rename-${group.id}`)?.focus();
}

async function cancelRename(id: number) {
    editingId.value = null;
    await nextTick();
    document.getElementById(`start-rename-${id}`)?.focus();
}

function saveRename(id: number) {
    renameForm.put(`/monitor-groups/${id}`, {
        preserveScroll: true,
        onSuccess: () => {
            editingId.value = null;
        },
    });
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

    router.delete(`/monitor-groups/${id}`, {
        preserveScroll: true,
        onFinish: () => {
            deletingId.value = null;
            confirmingId.value = null;
        },
    });
}

function countLabel(count: number): string {
    return count === 1 ? '1 monitor' : `${count} monitors`;
}
</script>

<template>
    <Head title="Groups" />

    <h1 class="flex items-baseline gap-2.5 text-2xl font-semibold tracking-tight">
        Groups
        <span v-if="groups.length > 0" class="text-base font-normal text-zinc-500 tabular-nums">
            {{ groups.length }}
        </span>
    </h1>

    <p class="mt-1.5 text-sm text-zinc-600 dark:text-zinc-400">
        Sort monitors by client or project. Each monitor belongs to one group at most; pick it in the monitor form.
    </p>

    <form class="mt-6 flex max-w-xl flex-col gap-2 sm:flex-row sm:items-start" novalidate @submit.prevent="createGroup">
        <div class="flex-1">
            <label for="name" class="sr-only">New group name</label>
            <input
                id="name"
                v-model="createForm.name"
                type="text"
                placeholder="New group, e.g. Client Dupont"
                autocomplete="off"
                :aria-invalid="createForm.errors.name ? 'true' : undefined"
                aria-describedby="name-error"
                class="field mt-0"
                :class="{ 'field-invalid': createForm.errors.name }"
            />
            <p v-if="createForm.errors.name" id="name-error" class="mt-2 text-sm text-red-700 dark:text-red-400">
                {{ createForm.errors.name }}
            </p>
        </div>
        <button type="submit" class="btn btn-primary h-10" :disabled="createForm.processing">
            {{ createForm.processing ? 'Adding…' : 'Add group' }}
        </button>
    </form>

    <div
        class="mt-6 max-w-xl overflow-hidden rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900"
    >
        <div v-if="groups.length === 0" class="px-6 py-12 text-center">
            <h2 class="text-base font-semibold">No groups yet</h2>
            <p class="mx-auto mt-1.5 max-w-sm text-sm text-zinc-600 dark:text-zinc-400">
                Add one above, then choose it when you create or edit a monitor.
            </p>
        </div>

        <ul v-else>
            <li
                v-for="group in groups"
                :key="group.id"
                class="flex min-h-16 items-center gap-4 border-zinc-200 px-4 py-3 not-first:border-t dark:border-zinc-800"
            >
                <form
                    v-if="editingId === group.id"
                    class="flex flex-1 flex-col gap-2 sm:flex-row sm:items-start"
                    novalidate
                    @submit.prevent="saveRename(group.id)"
                    @keydown.esc="cancelRename(group.id)"
                >
                    <div class="flex-1">
                        <label :for="`rename-${group.id}`" class="sr-only">Group name</label>
                        <input
                            :id="`rename-${group.id}`"
                            v-model="renameForm.name"
                            type="text"
                            autocomplete="off"
                            :aria-invalid="renameForm.errors.name ? 'true' : undefined"
                            :aria-describedby="`rename-error-${group.id}`"
                            class="field mt-0 h-9"
                            :class="{ 'field-invalid': renameForm.errors.name }"
                        />
                        <p
                            v-if="renameForm.errors.name"
                            :id="`rename-error-${group.id}`"
                            class="mt-2 text-sm text-red-700 dark:text-red-400"
                        >
                            {{ renameForm.errors.name }}
                        </p>
                    </div>
                    <div class="flex gap-1.5">
                        <button type="button" class="btn btn-small btn-secondary h-9" @click="cancelRename(group.id)">
                            Cancel
                        </button>
                        <button type="submit" class="btn btn-small btn-primary h-9" :disabled="renameForm.processing">
                            {{ renameForm.processing ? 'Saving…' : 'Save' }}
                        </button>
                    </div>
                </form>

                <template v-else>
                    <div class="min-w-0 flex-1">
                        <div class="truncate font-medium">{{ group.name }}</div>
                        <div class="text-[0.8125rem] text-zinc-600 tabular-nums dark:text-zinc-400">
                            {{ countLabel(group.monitors_count) }}
                        </div>
                    </div>

                    <div
                        v-if="confirmingId === group.id"
                        class="flex flex-col items-end gap-1.5"
                        @keydown.esc="cancelDelete(group.id)"
                    >
                        <span class="text-xs text-zinc-700 sm:text-sm dark:text-zinc-300">
                            Delete this group? Its monitors are kept.
                        </span>
                        <div class="flex gap-1.5">
                            <button
                                :id="`cancel-delete-${group.id}`"
                                type="button"
                                class="btn btn-small btn-secondary"
                                @click="cancelDelete(group.id)"
                            >
                                Cancel
                            </button>
                            <button
                                type="button"
                                class="btn btn-small btn-danger"
                                :disabled="deletingId === group.id"
                                @click="confirmDelete(group.id)"
                            >
                                {{ deletingId === group.id ? 'Deleting…' : 'Delete' }}
                            </button>
                        </div>
                    </div>

                    <div v-else class="flex shrink-0 gap-4">
                        <button :id="`start-rename-${group.id}`" type="button" class="link" @click="startRename(group)">
                            Rename
                        </button>
                        <button
                            :id="`delete-${group.id}`"
                            type="button"
                            class="link link-danger"
                            @click="askToDelete(group.id)"
                        >
                            Delete
                        </button>
                    </div>
                </template>
            </li>
        </ul>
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
