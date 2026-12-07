<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import { computed } from 'vue';

import { formatMinutes, weekdays, weekdaysFromMask } from '../lib/maintenance';
import type { MaintenanceKind, MaintenanceWindow } from '../types/maintenance-window';
import type { Monitor } from '../types/monitor';

const props = defineProps<{
    window?: MaintenanceWindow;
    monitors: Monitor[];
    monitorIds?: number[];
}>();

const browserTimezone = Intl.DateTimeFormat().resolvedOptions().timeZone;
const timezones = Intl.supportedValuesOf('timeZone');

const form = useForm({
    name: props.window?.name ?? '',
    kind: props.window?.kind ?? ('weekly' as MaintenanceKind),
    timezone: props.window?.timezone ?? browserTimezone,
    start_date: props.window?.start_date ?? '',
    start_time: props.window?.start_time.slice(0, 5) ?? '02:00',
    duration_minutes: props.window?.duration_minutes ?? 60,
    weekdays: props.window ? weekdaysFromMask(props.window.weekdays) : [],
    day_of_month: props.window?.day_of_month ?? ('' as number | ''),
    monitor_ids: props.monitorIds ?? [],
});

const kinds: { value: MaintenanceKind; label: string }[] = [
    { value: 'once', label: 'Once' },
    { value: 'daily', label: 'Every day' },
    { value: 'weekly', label: 'Every week' },
    { value: 'monthly', label: 'Every month' },
];

const durations = [30, 60, 120, 240, 480];

const weekdaysError = computed(() => Object.entries(form.errors).find(([field]) => field.startsWith('weekdays'))?.[1]);

const monitorsError = computed(
    () => Object.entries(form.errors).find(([field]) => field.startsWith('monitor_ids'))?.[1],
);

function submit() {
    if (props.window) {
        form.put(`/maintenance-windows/${props.window.id}`);
    } else {
        form.post('/maintenance-windows');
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
            <legend class="sr-only">Window</legend>
            <h2 class="text-sm font-semibold" aria-hidden="true">Window</h2>

            <div>
                <label for="name" class="block text-sm font-medium">Name</label>
                <input
                    id="name"
                    v-model="form.name"
                    type="text"
                    placeholder="WordPress updates"
                    :autofocus="!window"
                    :aria-invalid="form.errors.name ? 'true' : undefined"
                    aria-describedby="name-error"
                    class="field"
                    :class="{ 'field-invalid': form.errors.name }"
                />
                <p v-if="form.errors.name" id="name-error" class="mt-2 text-sm text-red-700 dark:text-red-400">
                    {{ form.errors.name }}
                </p>
            </div>
        </fieldset>

        <fieldset class="space-y-5 border-t border-zinc-200 p-6 dark:border-zinc-800">
            <legend class="sr-only">Schedule</legend>
            <h2 class="text-sm font-semibold" aria-hidden="true">Schedule</h2>

            <div>
                <span id="kind-label" class="block text-sm font-medium">Repeats</span>
                <div
                    role="radiogroup"
                    aria-labelledby="kind-label"
                    class="mt-1.5 grid grid-cols-2 gap-1 rounded-md bg-zinc-100 p-1 sm:grid-cols-4 dark:bg-zinc-800"
                >
                    <label
                        v-for="kind in kinds"
                        :key="kind.value"
                        class="cursor-pointer rounded px-3 py-1.5 text-center text-sm transition-colors duration-150 has-focus-visible:outline-2 has-focus-visible:outline-emerald-600"
                        :class="
                            form.kind === kind.value
                                ? 'bg-white font-medium text-zinc-900 shadow-sm dark:bg-zinc-950 dark:text-zinc-100'
                                : 'text-zinc-600 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100'
                        "
                    >
                        <input v-model="form.kind" type="radio" name="kind" :value="kind.value" class="sr-only" />
                        {{ kind.label }}
                    </label>
                </div>
                <p v-if="form.errors.kind" class="mt-2 text-sm text-red-700 dark:text-red-400">
                    {{ form.errors.kind }}
                </p>
            </div>

            <div v-if="form.kind === 'once'">
                <label for="start_date" class="block text-sm font-medium">Date</label>
                <input
                    id="start_date"
                    v-model="form.start_date"
                    type="date"
                    :aria-invalid="form.errors.start_date ? 'true' : undefined"
                    aria-describedby="start_date-error"
                    class="field w-auto"
                    :class="{ 'field-invalid': form.errors.start_date }"
                />
                <p
                    v-if="form.errors.start_date"
                    id="start_date-error"
                    class="mt-2 text-sm text-red-700 dark:text-red-400"
                >
                    {{ form.errors.start_date }}
                </p>
            </div>

            <fieldset v-if="form.kind === 'weekly'">
                <legend class="block text-sm font-medium">Days</legend>
                <div class="mt-1.5 flex flex-wrap gap-1.5">
                    <label
                        v-for="day in weekdays"
                        :key="day.value"
                        class="btn btn-small btn-secondary w-12 has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-emerald-600"
                        :class="{
                            'border-emerald-600 bg-emerald-50/60 dark:border-emerald-500 dark:bg-emerald-950/30':
                                form.weekdays.includes(day.value),
                        }"
                    >
                        <input v-model="form.weekdays" type="checkbox" :value="day.value" class="sr-only" />
                        <span aria-hidden="true">{{ day.short }}</span>
                        <span class="sr-only">{{ day.long }}</span>
                    </label>
                </div>
                <p v-if="weekdaysError" class="mt-2 text-sm text-red-700 dark:text-red-400">{{ weekdaysError }}</p>
            </fieldset>

            <div v-if="form.kind === 'monthly'">
                <label for="day_of_month" class="block text-sm font-medium">Day of the month</label>
                <input
                    id="day_of_month"
                    v-model="form.day_of_month"
                    type="number"
                    min="1"
                    max="31"
                    placeholder="1"
                    :aria-invalid="form.errors.day_of_month ? 'true' : undefined"
                    aria-describedby="day_of_month-help"
                    class="field w-24 tabular-nums"
                    :class="{ 'field-invalid': form.errors.day_of_month }"
                />
                <p
                    id="day_of_month-help"
                    class="mt-2 text-sm"
                    :class="
                        form.errors.day_of_month ? 'text-red-700 dark:text-red-400' : 'text-zinc-600 dark:text-zinc-400'
                    "
                >
                    {{ form.errors.day_of_month ?? 'Months without this day are skipped.' }}
                </p>
            </div>

            <div class="grid gap-5 sm:grid-cols-2">
                <div>
                    <label for="start_time" class="block text-sm font-medium">Starts at</label>
                    <input
                        id="start_time"
                        v-model="form.start_time"
                        type="time"
                        :aria-invalid="form.errors.start_time ? 'true' : undefined"
                        aria-describedby="start_time-error"
                        class="field tabular-nums"
                        :class="{ 'field-invalid': form.errors.start_time }"
                    />
                    <p
                        v-if="form.errors.start_time"
                        id="start_time-error"
                        class="mt-2 text-sm text-red-700 dark:text-red-400"
                    >
                        {{ form.errors.start_time }}
                    </p>
                </div>

                <div>
                    <label for="timezone" class="block text-sm font-medium">Time zone</label>
                    <input
                        id="timezone"
                        v-model="form.timezone"
                        type="text"
                        list="timezones"
                        autocomplete="off"
                        spellcheck="false"
                        :aria-invalid="form.errors.timezone ? 'true' : undefined"
                        aria-describedby="timezone-error"
                        class="field"
                        :class="{ 'field-invalid': form.errors.timezone }"
                    />
                    <datalist id="timezones">
                        <option v-for="timezone in timezones" :key="timezone" :value="timezone" />
                    </datalist>
                    <p
                        v-if="form.errors.timezone"
                        id="timezone-error"
                        class="mt-2 text-sm text-red-700 dark:text-red-400"
                    >
                        {{ form.errors.timezone }}
                    </p>
                </div>
            </div>

            <div>
                <label for="duration_minutes" class="block text-sm font-medium">Duration</label>
                <div class="mt-1.5 flex flex-wrap items-center gap-1.5">
                    <div class="relative">
                        <input
                            id="duration_minutes"
                            v-model="form.duration_minutes"
                            type="number"
                            min="1"
                            max="10080"
                            :aria-invalid="form.errors.duration_minutes ? 'true' : undefined"
                            aria-describedby="duration_minutes-help"
                            class="field mt-0 w-28 pr-12 tabular-nums"
                            :class="{ 'field-invalid': form.errors.duration_minutes }"
                        />
                        <span
                            class="pointer-events-none absolute inset-y-0 right-3 flex items-center text-sm text-zinc-500"
                            aria-hidden="true"
                            >min</span
                        >
                    </div>
                    <button
                        v-for="minutes in durations"
                        :key="minutes"
                        type="button"
                        class="btn btn-small btn-secondary"
                        :aria-pressed="form.duration_minutes === minutes"
                        :class="{
                            'border-emerald-600 bg-emerald-50/60 dark:border-emerald-500 dark:bg-emerald-950/30':
                                form.duration_minutes === minutes,
                        }"
                        @click="form.duration_minutes = minutes"
                    >
                        {{ formatMinutes(minutes) }}
                    </button>
                </div>
                <p
                    id="duration_minutes-help"
                    class="mt-2 text-sm"
                    :class="
                        form.errors.duration_minutes
                            ? 'text-red-700 dark:text-red-400'
                            : 'text-zinc-600 dark:text-zinc-400'
                    "
                >
                    {{ form.errors.duration_minutes ?? 'Up to 7 days. A window can run past midnight.' }}
                </p>
            </div>
        </fieldset>

        <fieldset class="space-y-3 border-t border-zinc-200 p-6 dark:border-zinc-800">
            <legend class="sr-only">Monitors</legend>
            <h2 class="text-sm font-semibold" aria-hidden="true">Monitors</h2>

            <template v-if="monitors.length > 0">
                <p class="text-sm text-zinc-600 dark:text-zinc-400">
                    During the window these monitors are not checked, so no incident or alert is raised.
                </p>
                <ul class="space-y-2.5">
                    <li v-for="monitor in monitors" :key="monitor.id">
                        <label class="flex w-fit cursor-pointer items-center gap-2.5 text-sm">
                            <input
                                v-model="form.monitor_ids"
                                type="checkbox"
                                :value="monitor.id"
                                class="size-4 rounded border-zinc-300 accent-emerald-600 dark:accent-emerald-500"
                            />
                            <span class="font-medium">{{ monitor.name }}</span>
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
            <Link href="/maintenance-windows" class="btn btn-secondary">Cancel</Link>
            <button type="submit" class="btn btn-primary" :disabled="form.processing">
                <template v-if="window">{{ form.processing ? 'Saving…' : 'Save changes' }}</template>
                <template v-else>{{ form.processing ? 'Creating…' : 'Create window' }}</template>
            </button>
        </div>
    </form>
</template>
