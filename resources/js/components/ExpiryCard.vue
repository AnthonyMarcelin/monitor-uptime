<script setup lang="ts">
import { computed } from 'vue';

import { formatDate } from '../lib/format';

const props = defineProps<{
    label: string;
    enabled: boolean;
    expiresAt: string | null;
    error: string | null;
    emptyText: string;
    now: number;
}>();

const DAY_MS = 86_400_000;

const daysLeft = computed(() =>
    props.expiresAt === null ? null : Math.floor((new Date(props.expiresAt).getTime() - props.now) / DAY_MS),
);

const value = computed(() => {
    const days = daysLeft.value;

    if (days === null) {
        return null;
    }

    if (days < 0) {
        return days === -1 ? 'Expired yesterday' : `Expired ${-days} days ago`;
    }

    if (days === 0) {
        return 'Expires today';
    }

    return days === 1 ? 'Expires tomorrow' : `Expires in ${days} days`;
});

const tone = computed(() => {
    const days = daysLeft.value;

    if (days === null || days > 30) {
        return '';
    }

    return days <= 7 ? 'text-red-700 dark:text-red-400' : 'text-amber-700 dark:text-amber-400';
});
</script>

<template>
    <div class="min-w-0 rounded-lg border border-zinc-200 bg-white px-5 py-4 dark:border-zinc-800 dark:bg-zinc-900">
        <dt class="text-sm text-zinc-600 dark:text-zinc-400">{{ label }}</dt>

        <template v-if="!enabled">
            <dd class="mt-1 text-lg font-semibold tracking-tight text-zinc-500">Off</dd>
            <dd class="mt-0.5 text-sm text-zinc-600 dark:text-zinc-400">Turn it on in the monitor settings.</dd>
        </template>

        <template v-else-if="error">
            <dd class="mt-1 text-lg font-semibold tracking-tight text-red-700 dark:text-red-400">Check failed</dd>
            <dd class="mt-0.5 truncate text-sm text-zinc-600 dark:text-zinc-400" :title="error">{{ error }}</dd>
        </template>

        <template v-else-if="expiresAt">
            <dd class="mt-1 text-lg font-semibold tracking-tight tabular-nums" :class="tone">{{ value }}</dd>
            <dd class="mt-0.5 text-sm text-zinc-600 tabular-nums dark:text-zinc-400">{{ formatDate(expiresAt) }}</dd>
        </template>

        <dd v-else class="mt-1 text-lg font-semibold tracking-tight text-zinc-500">{{ emptyText }}</dd>
    </div>
</template>
