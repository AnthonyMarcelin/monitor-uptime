<script setup lang="ts">
import { computed } from 'vue';

import { formatDuration, formatTimeOrDateTime } from '../lib/format';
import type { Monitor } from '../types/monitor';

const props = defineProps<{
    monitor: Monitor;
    now: number;
    labelClass?: string;
    maintenanceUntil?: string | null;
}>();

const inMaintenance = computed(() => !props.monitor.paused && props.maintenanceUntil != null);

const dot = computed(() => {
    if (props.monitor.paused) {
        return 'bg-amber-500';
    }

    if (inMaintenance.value) {
        return 'bg-sky-500';
    }

    if (props.monitor.status === 'up') {
        return 'bg-emerald-500';
    }

    if (props.monitor.status === 'down') {
        return 'bg-red-600';
    }

    return 'bg-zinc-400';
});

const label = computed(() => {
    const { paused, status, status_changed_at } = props.monitor;

    if (paused) {
        return 'Paused';
    }

    if (props.maintenanceUntil) {
        return `Maintenance until ${formatTimeOrDateTime(props.maintenanceUntil)}`;
    }

    if (status === null || status_changed_at === null) {
        return 'Not checked yet';
    }

    const elapsed = props.now - new Date(status_changed_at).getTime();
    const since = elapsed < 60_000 ? 'just now' : formatDuration(elapsed);

    return status === 'up' ? `Up ${since}` : `Down ${since}`;
});

const isDown = computed(() => props.monitor.status === 'down' && !props.monitor.paused && !inMaintenance.value);
</script>

<template>
    <span
        class="flex items-center gap-2"
        :class="isDown ? 'font-medium text-red-700 dark:text-red-400' : 'text-zinc-600 dark:text-zinc-400'"
    >
        <span class="size-2 shrink-0 rounded-full" :class="dot" aria-hidden="true" />
        <span class="tabular-nums" :class="labelClass">{{ label }}</span>
    </span>
</template>
