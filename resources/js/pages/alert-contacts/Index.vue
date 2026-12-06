<script setup lang="ts">
import { Head, Link, router } from '@inertiajs/vue3';
import { nextTick, ref } from 'vue';

import AppLayout from '../../layouts/AppLayout.vue';
import type { AlertContact, AlertKind } from '../../types/alert-contact';

defineOptions({ layout: AppLayout });

defineProps<{ contacts: AlertContact[] }>();

const kindLabels: Record<AlertKind, string> = {
    email: 'Email',
    ntfy: 'ntfy',
};

const testingId = ref<number | null>(null);

function sendTest(id: number) {
    testingId.value = id;

    router.post(
        `/alert-contacts/${id}/test`,
        {},
        {
            preserveScroll: true,
            onFinish: () => {
                testingId.value = null;
            },
        },
    );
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

    router.delete(`/alert-contacts/${id}`, {
        preserveScroll: true,
        onFinish: () => {
            deletingId.value = null;
            confirmingId.value = null;
        },
    });
}
</script>

<template>
    <Head title="Alert contacts" />

    <div class="flex items-center justify-between gap-4">
        <h1 class="flex items-baseline gap-2.5 text-2xl font-semibold tracking-tight">
            Alert contacts
            <span v-if="contacts.length > 0" class="text-base font-normal text-zinc-500 tabular-nums">
                {{ contacts.length }}
            </span>
        </h1>
        <Link v-if="contacts.length > 0" href="/alert-contacts/create" class="btn btn-primary">Add contact</Link>
    </div>

    <p class="mt-1.5 text-sm text-zinc-600 dark:text-zinc-400">
        Every enabled contact is alerted when a monitor goes down and when it recovers.
    </p>

    <div class="mt-6 overflow-hidden rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
        <div v-if="contacts.length === 0" class="flex flex-col items-center px-6 py-16 text-center">
            <h2 class="text-base font-semibold">No alert contacts yet</h2>
            <p class="mt-1.5 max-w-sm text-sm text-zinc-600 dark:text-zinc-400">
                Add an email address or an ntfy topic to hear about downtime as it happens.
            </p>
            <Link href="/alert-contacts/create" class="btn btn-primary mt-6">Add your first contact</Link>
        </div>

        <table v-else class="w-full table-fixed text-left text-sm">
            <thead class="bg-zinc-50 text-xs font-medium tracking-wide text-zinc-500 uppercase dark:bg-zinc-900/60">
                <tr>
                    <th scope="col" class="px-4 py-2.5">Contact</th>
                    <th scope="col" class="hidden w-24 px-4 py-2.5 sm:table-cell">Type</th>
                    <th scope="col" class="hidden w-28 px-4 py-2.5 md:table-cell">Status</th>
                    <th scope="col" class="w-44 px-4 py-2.5 sm:w-64">
                        <span class="sr-only">Actions</span>
                    </th>
                </tr>
            </thead>
            <tbody>
                <tr
                    v-for="contact in contacts"
                    :key="contact.id"
                    class="border-t border-zinc-200 transition-colors duration-150 hover:bg-zinc-50 dark:border-zinc-800 dark:hover:bg-zinc-800/50"
                >
                    <td class="px-4 py-3">
                        <div class="truncate font-medium">{{ contact.name }}</div>
                        <div
                            class="truncate font-mono text-[0.8125rem] text-zinc-600 dark:text-zinc-400"
                            :title="contact.target"
                        >
                            {{ contact.target }}
                        </div>
                    </td>
                    <td class="hidden px-4 py-3 text-zinc-600 sm:table-cell dark:text-zinc-400">
                        {{ kindLabels[contact.kind] }}
                    </td>
                    <td class="hidden px-4 py-3 md:table-cell">
                        <span class="flex items-center gap-1.5">
                            <span
                                class="size-2 rounded-full"
                                :class="contact.enabled ? 'bg-emerald-600' : 'bg-zinc-400'"
                                aria-hidden="true"
                            />
                            <span :class="contact.enabled ? '' : 'text-zinc-600 dark:text-zinc-400'">
                                {{ contact.enabled ? 'Enabled' : 'Disabled' }}
                            </span>
                        </span>
                    </td>
                    <td class="px-4 py-3 text-right">
                        <div
                            v-if="confirmingId === contact.id"
                            class="flex flex-col items-end gap-1.5"
                            @keydown.esc="cancelDelete(contact.id)"
                        >
                            <span class="text-xs text-zinc-700 sm:text-sm dark:text-zinc-300"
                                >Delete this contact?</span
                            >
                            <div class="flex gap-1.5">
                                <button
                                    :id="`cancel-delete-${contact.id}`"
                                    type="button"
                                    class="btn btn-small btn-secondary"
                                    @click="cancelDelete(contact.id)"
                                >
                                    Cancel
                                </button>
                                <button
                                    type="button"
                                    class="btn btn-small btn-danger"
                                    :disabled="deletingId === contact.id"
                                    @click="confirmDelete(contact.id)"
                                >
                                    {{ deletingId === contact.id ? 'Deleting…' : 'Delete' }}
                                </button>
                            </div>
                        </div>

                        <div v-else class="flex flex-wrap justify-end gap-x-4 gap-y-1">
                            <button
                                type="button"
                                class="link disabled:cursor-wait disabled:opacity-60"
                                :disabled="testingId !== null"
                                @click="sendTest(contact.id)"
                            >
                                {{ testingId === contact.id ? 'Sending…' : 'Send test' }}
                            </button>
                            <Link :href="`/alert-contacts/${contact.id}/edit`" class="link">Edit</Link>
                            <button
                                :id="`delete-${contact.id}`"
                                type="button"
                                class="link link-danger"
                                @click="askToDelete(contact.id)"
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
