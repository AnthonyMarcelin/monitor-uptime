<script setup lang="ts">
import { Head, router, useForm, usePage } from '@inertiajs/vue3';
import { computed, nextTick, onUnmounted, ref } from 'vue';

import AppLayout from '../../layouts/AppLayout.vue';
import { formatDate, formatTimeOrDateTime } from '../../lib/format';
import type { ApiKey, NewApiKey } from '../../types/api-key';

defineOptions({ layout: AppLayout });

defineProps<{ keys: ApiKey[] }>();

const page = usePage();
const newKey = computed(() => page.flash.new_key as NewApiKey | undefined);

const createForm = useForm({ name: '' });

function createKey() {
    createForm.post('/api-keys', {
        preserveScroll: true,
        onSuccess: () => createForm.reset(),
    });
}

const copied = ref<boolean | null>(null);
let copiedTimer: ReturnType<typeof setTimeout> | undefined;

async function copyToken() {
    const element = document.getElementById('new-token');

    if (!element) {
        return;
    }

    try {
        await navigator.clipboard.writeText(element.textContent ?? '');
        copied.value = true;
    } catch {
        window.getSelection()?.selectAllChildren(element);
        copied.value = false;
    }

    clearTimeout(copiedTimer);
    copiedTimer = setTimeout(() => (copied.value = null), 4000);
}

const copyLabel = computed(() => {
    if (copied.value === null) {
        return 'Copy';
    }

    return copied.value ? 'Copied' : 'Selected';
});

const copyAnnouncement = computed(() => {
    if (copied.value === null) {
        return '';
    }

    return copied.value
        ? 'Copied to clipboard'
        : 'The browser blocked copying. The key is selected: press Ctrl+C or Cmd+C.';
});

onUnmounted(() => clearTimeout(copiedTimer));

const confirmingId = ref<number | null>(null);
const revokingId = ref<number | null>(null);

async function askToRevoke(id: number) {
    confirmingId.value = id;
    await nextTick();
    document.getElementById(`cancel-revoke-${id}`)?.focus();
}

async function cancelRevoke(id: number) {
    confirmingId.value = null;
    await nextTick();
    document.getElementById(`revoke-${id}`)?.focus();
}

function confirmRevoke(id: number) {
    revokingId.value = id;

    router.delete(`/api-keys/${id}`, {
        preserveScroll: true,
        onFinish: () => {
            revokingId.value = null;
            confirmingId.value = null;
        },
    });
}

function lastUsedLabel(key: ApiKey): string {
    return key.last_used_at ? `Last used ${formatTimeOrDateTime(key.last_used_at)}` : 'Never used';
}
</script>

<template>
    <Head title="API keys" />

    <h1 class="flex items-baseline gap-2.5 text-2xl font-semibold tracking-tight">
        API keys
        <span v-if="keys.length > 0" class="text-base font-normal text-zinc-500 tabular-nums">
            {{ keys.length }}
        </span>
    </h1>

    <p class="mt-1.5 max-w-xl text-sm text-zinc-600 dark:text-zinc-400">
        Give an agent or a script read access to monitors and incidents through the API. Send the key as a Bearer token:
        <code class="font-mono text-[0.8125rem]">Authorization: Bearer mu_…</code>
    </p>

    <section
        v-if="newKey"
        aria-labelledby="new-key-title"
        class="mt-6 max-w-xl rounded-lg border border-emerald-300 bg-white px-5 py-4 dark:border-emerald-900 dark:bg-zinc-900"
    >
        <h2 id="new-key-title" class="text-base font-semibold">Key “{{ newKey.name }}” created</h2>
        <p class="mt-1 text-sm text-zinc-600 dark:text-zinc-400">
            Copy it now: it is shown only once. If you lose it, revoke it and create a new one.
        </p>

        <div class="mt-3 flex items-center gap-2">
            <code
                id="new-token"
                class="min-w-0 flex-1 truncate rounded-md border border-zinc-200 bg-zinc-50 px-3 py-2 font-mono text-[0.8125rem] dark:border-zinc-800 dark:bg-zinc-950"
                >{{ newKey.token }}</code
            >
            <button type="button" class="btn btn-secondary shrink-0" @click="copyToken">
                {{ copyLabel }}
            </button>
        </div>
        <p
            class="mt-2 min-h-5 text-sm text-zinc-600 dark:text-zinc-400"
            :class="{ 'sr-only': copied !== false }"
            aria-live="polite"
        >
            {{ copyAnnouncement }}
        </p>
    </section>

    <form class="mt-6 flex max-w-xl flex-col gap-2 sm:flex-row sm:items-start" novalidate @submit.prevent="createKey">
        <div class="flex-1">
            <label for="name" class="sr-only">New key name</label>
            <input
                id="name"
                v-model="createForm.name"
                type="text"
                placeholder="New key, e.g. Claude agent"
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
            {{ createForm.processing ? 'Creating…' : 'Create key' }}
        </button>
    </form>

    <div
        class="mt-6 max-w-xl overflow-hidden rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900"
    >
        <div v-if="keys.length === 0" class="px-6 py-12 text-center">
            <h2 class="text-base font-semibold">No API keys yet</h2>
            <p class="mx-auto mt-1.5 max-w-sm text-sm text-zinc-600 dark:text-zinc-400">
                Create one above, one per agent or script, so you can revoke each on its own.
            </p>
        </div>

        <ul v-else>
            <li
                v-for="key in keys"
                :key="key.id"
                class="flex min-h-16 items-center gap-4 border-zinc-200 px-4 py-3 not-first:border-t dark:border-zinc-800"
            >
                <div class="min-w-0 flex-1">
                    <div class="truncate font-medium">{{ key.name }}</div>
                    <div class="text-[0.8125rem] text-zinc-600 tabular-nums dark:text-zinc-400">
                        Created {{ formatDate(key.created_at) }} · {{ lastUsedLabel(key) }}
                    </div>
                </div>

                <div
                    v-if="confirmingId === key.id"
                    class="flex flex-col items-end gap-1.5"
                    @keydown.esc="cancelRevoke(key.id)"
                >
                    <span class="text-xs text-zinc-700 sm:text-sm dark:text-zinc-300">
                        Revoke this key? Anything using it loses access.
                    </span>
                    <div class="flex gap-1.5">
                        <button
                            :id="`cancel-revoke-${key.id}`"
                            type="button"
                            class="btn btn-small btn-secondary"
                            @click="cancelRevoke(key.id)"
                        >
                            Cancel
                        </button>
                        <button
                            type="button"
                            class="btn btn-small btn-danger"
                            :disabled="revokingId === key.id"
                            @click="confirmRevoke(key.id)"
                        >
                            {{ revokingId === key.id ? 'Revoking…' : 'Revoke' }}
                        </button>
                    </div>
                </div>

                <button
                    v-else
                    :id="`revoke-${key.id}`"
                    type="button"
                    class="link link-danger shrink-0"
                    @click="askToRevoke(key.id)"
                >
                    Revoke
                </button>
            </li>
        </ul>
    </div>
</template>

<style scoped>
@reference '../../../css/app.css';

.link {
    @apply cursor-pointer rounded-sm text-sm font-medium transition-colors duration-150;
    @apply focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-600;
}

.link-danger {
    @apply text-red-700 hover:text-red-800 dark:text-red-400 dark:hover:text-red-300;
}
</style>
