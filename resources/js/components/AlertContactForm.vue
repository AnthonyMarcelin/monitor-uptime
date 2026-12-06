<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import { computed } from 'vue';

import type { AlertContact, AlertKind } from '../types/alert-contact';

const props = defineProps<{ contact?: AlertContact }>();

const form = useForm({
    name: props.contact?.name ?? '',
    kind: props.contact?.kind ?? ('email' as AlertKind),
    target: props.contact?.target ?? '',
    enabled: props.contact?.enabled ?? true,
    alert_all_monitors: true,
});

const kinds: { value: AlertKind; label: string; description: string }[] = [
    { value: 'email', label: 'Email', description: 'A message to an inbox.' },
    { value: 'ntfy', label: 'ntfy', description: 'A push notification to a phone or desktop.' },
];

const target = computed(() =>
    form.kind === 'email'
        ? {
              label: 'Email address',
              type: 'email',
              placeholder: 'you@example.com',
              help: 'Down and recovery alerts go to this address.',
          }
        : {
              label: 'Topic URL',
              type: 'url',
              placeholder: 'https://ntfy.sh/my-topic',
              help: 'The ntfy server followed by the topic. Subscribe to the same topic in the ntfy app.',
          },
);

function submit() {
    if (props.contact) {
        form.put(`/alert-contacts/${props.contact.id}`);
    } else {
        form.post('/alert-contacts');
    }
}
</script>

<template>
    <form
        class="max-w-xl rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900"
        novalidate
        @submit.prevent="submit"
    >
        <div class="space-y-5 p-6">
            <div>
                <label for="name" class="block text-sm font-medium">Name</label>
                <input
                    id="name"
                    v-model="form.name"
                    type="text"
                    placeholder="My phone"
                    :autofocus="!contact"
                    :aria-invalid="form.errors.name ? 'true' : undefined"
                    aria-describedby="name-error"
                    class="field"
                    :class="{ 'field-invalid': form.errors.name }"
                />
                <p v-if="form.errors.name" id="name-error" class="mt-2 text-sm text-red-700 dark:text-red-400">
                    {{ form.errors.name }}
                </p>
            </div>

            <fieldset>
                <legend class="block text-sm font-medium">Type</legend>
                <div class="mt-2 grid gap-2 sm:grid-cols-2">
                    <label
                        v-for="kind in kinds"
                        :key="kind.value"
                        class="flex cursor-pointer gap-3 rounded-md border px-3.5 py-3 transition-colors duration-150 has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-emerald-600"
                        :class="
                            form.kind === kind.value
                                ? 'border-emerald-600 bg-emerald-50/60 dark:border-emerald-500 dark:bg-emerald-950/30'
                                : 'border-zinc-300 hover:bg-zinc-50 dark:border-zinc-700 dark:hover:bg-zinc-800/50'
                        "
                    >
                        <input
                            v-model="form.kind"
                            type="radio"
                            name="kind"
                            :value="kind.value"
                            class="mt-0.5 size-4 accent-emerald-600 focus-visible:outline-none dark:accent-emerald-500"
                        />
                        <span>
                            <span class="block text-sm font-medium">{{ kind.label }}</span>
                            <span class="block text-sm text-zinc-600 dark:text-zinc-400">{{ kind.description }}</span>
                        </span>
                    </label>
                </div>
                <p v-if="form.errors.kind" class="mt-2 text-sm text-red-700 dark:text-red-400">
                    {{ form.errors.kind }}
                </p>
            </fieldset>

            <div>
                <label for="target" class="block text-sm font-medium">{{ target.label }}</label>
                <input
                    id="target"
                    v-model="form.target"
                    :type="target.type"
                    :placeholder="target.placeholder"
                    autocomplete="off"
                    :aria-invalid="form.errors.target ? 'true' : undefined"
                    aria-describedby="target-help"
                    class="field font-mono"
                    :class="{ 'field-invalid': form.errors.target }"
                />
                <p
                    id="target-help"
                    class="mt-2 text-sm"
                    :class="form.errors.target ? 'text-red-700 dark:text-red-400' : 'text-zinc-600 dark:text-zinc-400'"
                >
                    {{ form.errors.target ?? target.help }}
                </p>
            </div>

            <div>
                <label class="flex w-fit cursor-pointer items-center gap-2.5 text-sm font-medium">
                    <input
                        v-model="form.enabled"
                        type="checkbox"
                        aria-describedby="enabled-help"
                        class="size-4 rounded border-zinc-300 accent-emerald-600 dark:accent-emerald-500"
                    />
                    Enabled
                </label>
                <p id="enabled-help" class="mt-1.5 ml-6.5 text-sm text-zinc-600 dark:text-zinc-400">
                    When off, this contact receives no alerts. Test alerts still work.
                </p>
            </div>

            <div v-if="!contact">
                <label class="flex w-fit cursor-pointer items-center gap-2.5 text-sm font-medium">
                    <input
                        v-model="form.alert_all_monitors"
                        type="checkbox"
                        aria-describedby="alert_all_monitors-help"
                        class="size-4 rounded border-zinc-300 accent-emerald-600 dark:accent-emerald-500"
                    />
                    Alert for all monitors
                </label>
                <p id="alert_all_monitors-help" class="mt-1.5 ml-6.5 text-sm text-zinc-600 dark:text-zinc-400">
                    Adds this contact to every existing monitor. You can change it per monitor later.
                </p>
            </div>
        </div>

        <div class="flex justify-end gap-3 border-t border-zinc-200 px-6 py-4 dark:border-zinc-800">
            <Link href="/alert-contacts" class="btn btn-secondary">Cancel</Link>
            <button type="submit" class="btn btn-primary" :disabled="form.processing">
                <template v-if="contact">{{ form.processing ? 'Saving…' : 'Save changes' }}</template>
                <template v-else>{{ form.processing ? 'Creating…' : 'Create contact' }}</template>
            </button>
        </div>
    </form>
</template>
