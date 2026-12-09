<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import { computed, ref, watch } from 'vue';

import type { Monitor } from '../types/monitor';
import type { StatusPage } from '../types/status-page';

const props = defineProps<{
    page?: StatusPage;
    monitors: Monitor[];
    monitorIds?: number[];
}>();

const form = useForm({
    name: props.page?.name ?? '',
    slug: props.page?.slug ?? '',
    description: props.page?.description ?? '',
    published: props.page?.published ?? true,
    monitor_ids: props.monitorIds ?? [],
});

const slugEdited = ref(props.page !== undefined);

function slugify(text: string): string {
    return text
        .normalize('NFD')
        .replace(/[̀-ͯ]/g, '')
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, '-')
        .replace(/^-+|-+$/g, '')
        .slice(0, 100);
}

watch(
    () => form.name,
    (name) => {
        if (!slugEdited.value) {
            form.slug = slugify(name);
        }
    },
);

const publicPrefix = computed(() => `${window.location.host}/status/`);

const monitorsError = computed(
    () => Object.entries(form.errors).find(([field]) => field.startsWith('monitor_ids'))?.[1],
);

function submit() {
    if (props.page) {
        form.put(`/status-pages/${props.page.id}`);
    } else {
        form.post('/status-pages');
    }
}
</script>

<template>
    <form
        class="max-w-xl rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900"
        novalidate
        @submit.prevent="submit"
    >
        <fieldset class="space-y-5 p-6">
            <legend class="sr-only">Page</legend>
            <h2 class="text-sm font-semibold" aria-hidden="true">Page</h2>

            <div>
                <label for="name" class="block text-sm font-medium">Name</label>
                <input
                    id="name"
                    v-model="form.name"
                    type="text"
                    placeholder="Client Dupont"
                    :autofocus="!page"
                    :aria-invalid="form.errors.name ? 'true' : undefined"
                    aria-describedby="name-error"
                    class="field"
                    :class="{ 'field-invalid': form.errors.name }"
                />
                <p v-if="form.errors.name" id="name-error" class="mt-2 text-sm text-red-700 dark:text-red-400">
                    {{ form.errors.name }}
                </p>
            </div>

            <div>
                <label for="slug" class="block text-sm font-medium">Address</label>
                <div
                    class="field flex items-center gap-0 px-0 focus-within:border-emerald-600 focus-within:ring-3 focus-within:ring-emerald-600/20 dark:focus-within:border-emerald-500 dark:focus-within:ring-emerald-500/25"
                    :class="{ 'field-invalid': form.errors.slug }"
                >
                    <span class="truncate pl-3 font-mono text-[0.8125rem] text-zinc-500" aria-hidden="true">
                        {{ publicPrefix }}
                    </span>
                    <input
                        id="slug"
                        v-model="form.slug"
                        type="text"
                        placeholder="client-dupont"
                        autocomplete="off"
                        spellcheck="false"
                        :aria-invalid="form.errors.slug ? 'true' : undefined"
                        aria-describedby="slug-help"
                        class="h-full min-w-0 flex-1 bg-transparent pr-3 font-mono text-[0.8125rem] outline-none"
                        @input="slugEdited = true"
                    />
                </div>
                <p
                    id="slug-help"
                    class="mt-2 text-sm"
                    :class="form.errors.slug ? 'text-red-700 dark:text-red-400' : 'text-zinc-600 dark:text-zinc-400'"
                >
                    {{
                        form.errors.slug ??
                        'Lowercase letters, digits and dashes. Anyone with this link can see the page.'
                    }}
                </p>
            </div>

            <div>
                <label for="description" class="block text-sm font-medium">Description</label>
                <textarea
                    id="description"
                    v-model="form.description"
                    rows="3"
                    placeholder="Live status of the services we run for Dupont."
                    :aria-invalid="form.errors.description ? 'true' : undefined"
                    aria-describedby="description-help"
                    class="field h-auto py-2"
                    :class="{ 'field-invalid': form.errors.description }"
                />
                <p
                    id="description-help"
                    class="mt-2 text-sm"
                    :class="
                        form.errors.description ? 'text-red-700 dark:text-red-400' : 'text-zinc-600 dark:text-zinc-400'
                    "
                >
                    {{ form.errors.description ?? 'Optional. Shown under the title.' }}
                </p>
            </div>

            <div>
                <label class="flex w-fit cursor-pointer items-center gap-2.5 text-sm font-medium">
                    <input
                        v-model="form.published"
                        type="checkbox"
                        aria-describedby="published-help"
                        class="size-4 rounded border-zinc-300 accent-emerald-600 dark:accent-emerald-500"
                    />
                    Published
                </label>
                <p id="published-help" class="mt-1.5 ml-6.5 text-sm text-zinc-600 dark:text-zinc-400">
                    When off, the address shows a 404.
                </p>
            </div>
        </fieldset>

        <fieldset class="space-y-3 border-t border-zinc-200 p-6 dark:border-zinc-800">
            <legend class="sr-only">Monitors</legend>
            <h2 class="text-sm font-semibold" aria-hidden="true">Monitors</h2>

            <template v-if="monitors.length > 0">
                <p class="text-sm text-zinc-600 dark:text-zinc-400">
                    Only their names, status and uptime are shown. URLs and error details stay private.
                </p>
                <ul class="space-y-2.5">
                    <li v-for="monitor in monitors" :key="monitor.id">
                        <label class="flex w-fit cursor-pointer items-start gap-2.5 text-sm">
                            <input
                                v-model="form.monitor_ids"
                                type="checkbox"
                                :value="monitor.id"
                                class="mt-0.5 size-4 rounded border-zinc-300 accent-emerald-600 dark:accent-emerald-500"
                            />
                            <span class="min-w-0">
                                <span class="font-medium">{{ monitor.name }}</span>
                                <span
                                    class="block truncate font-mono text-[0.8125rem] text-zinc-600 dark:text-zinc-400"
                                >
                                    {{ monitor.url }}
                                </span>
                            </span>
                        </label>
                    </li>
                </ul>
                <p v-if="monitorsError" class="text-sm text-red-700 dark:text-red-400">{{ monitorsError }}</p>
            </template>

            <p v-else class="text-sm text-zinc-600 dark:text-zinc-400">
                No monitors yet.
                <Link
                    href="/monitors/create"
                    class="font-medium text-zinc-900 underline-offset-2 hover:underline dark:text-zinc-100"
                    >Add one</Link
                >
                first.
            </p>
        </fieldset>

        <div class="flex justify-end gap-3 border-t border-zinc-200 px-6 py-4 dark:border-zinc-800">
            <Link href="/status-pages" class="btn btn-secondary">Cancel</Link>
            <button type="submit" class="btn btn-primary" :disabled="form.processing">
                <template v-if="page">{{ form.processing ? 'Saving…' : 'Save changes' }}</template>
                <template v-else>{{ form.processing ? 'Creating…' : 'Create page' }}</template>
            </button>
        </div>
    </form>
</template>
