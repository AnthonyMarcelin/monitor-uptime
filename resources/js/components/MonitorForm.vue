<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';

import type { Monitor } from '../types/monitor';

const props = defineProps<{ monitor?: Monitor }>();

const form = useForm({
    name: props.monitor?.name ?? '',
    url: props.monitor?.url ?? '',
    interval_seconds: props.monitor?.interval_seconds ?? 300,
    timeout_seconds: props.monitor?.timeout_seconds ?? 30,
    status_code_min: props.monitor?.status_code_min ?? 200,
    status_code_max: props.monitor?.status_code_max ?? 299,
    follow_redirects: props.monitor?.follow_redirects ?? true,
});

function submit() {
    if (props.monitor) {
        form.put(`/monitors/${props.monitor.id}`);
    } else {
        form.post('/monitors');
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
            <legend class="sr-only">Target</legend>
            <h2 class="text-sm font-semibold" aria-hidden="true">Target</h2>

            <div>
                <label for="name" class="block text-sm font-medium">Name</label>
                <input
                    id="name"
                    v-model="form.name"
                    type="text"
                    placeholder="Client website"
                    :autofocus="!monitor"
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
                <label for="url" class="block text-sm font-medium">URL</label>
                <input
                    id="url"
                    v-model="form.url"
                    type="url"
                    placeholder="https://example.com"
                    autocomplete="off"
                    :aria-invalid="form.errors.url ? 'true' : undefined"
                    aria-describedby="url-error"
                    class="field font-mono"
                    :class="{ 'field-invalid': form.errors.url }"
                />
                <p v-if="form.errors.url" id="url-error" class="mt-2 text-sm text-red-700 dark:text-red-400">
                    {{ form.errors.url }}
                </p>
            </div>
        </fieldset>

        <div class="flex justify-end gap-3 border-t border-zinc-200 px-6 py-4 dark:border-zinc-800">
            <Link href="/monitors" class="btn btn-secondary">Cancel</Link>
            <button type="submit" class="btn btn-primary" :disabled="form.processing">
                <template v-if="monitor">{{ form.processing ? 'Saving…' : 'Save changes' }}</template>
                <template v-else>{{ form.processing ? 'Creating…' : 'Create monitor' }}</template>
            </button>
        </div>
    </form>
</template>
