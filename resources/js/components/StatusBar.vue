<script setup lang="ts">
import { computed } from 'vue';

import type { Bar, BarStatus } from '../types/monitor';

const props = defineProps<{ bars: Bar[]; uptime: number | null; label: string }>();

const colors: Record<BarStatus, string> = {
    up: 'bg-emerald-500',
    down: 'bg-red-600',
    no_data: 'bg-zinc-200 dark:bg-zinc-700',
};

const labels: Record<BarStatus, string> = {
    up: 'Up',
    down: 'Down',
    no_data: 'No data',
};

const uptimeLabel = computed(() => {
    if (props.uptime === null) {
        return 'No data';
    }

    return `${Math.floor(props.uptime * 100) / 100}%`;
});

const HOUR = 3_600_000;
const DAY = 24 * HOUR;

function time(iso: string): string {
    return new Date(iso).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}

function day(iso: string): string {
    return new Date(iso).toLocaleDateString([], { month: 'short', day: 'numeric', timeZone: 'UTC' });
}

function range(bar: Bar): string {
    const duration = new Date(bar.ends_at).getTime() - new Date(bar.starts_at).getTime();

    if (duration < 6 * HOUR) {
        return `${time(bar.starts_at)} – ${time(bar.ends_at)}`;
    }

    if (duration < DAY) {
        const date = new Date(bar.starts_at).toLocaleDateString([], { month: 'short', day: 'numeric' });

        return `${date}, ${time(bar.starts_at)} – ${time(bar.ends_at)}`;
    }

    const lastDay = new Date(new Date(bar.ends_at).getTime() - DAY).toISOString();

    return duration === DAY ? day(bar.starts_at) : `${day(bar.starts_at)} – ${day(lastDay)}`;
}

function tooltip(bar: Bar): string {
    const parts = [range(bar), labels[bar.status]];

    if (bar.latency_ms !== null) {
        parts.push(`${bar.latency_ms} ms`);
    }

    return parts.join(' · ');
}
</script>

<template>
    <div>
        <span class="sr-only">{{ label }}: {{ uptimeLabel }} up</span>
        <div class="flex h-6 gap-px" aria-hidden="true">
            <span
                v-for="bar in bars"
                :key="bar.starts_at"
                class="flex-1 rounded-[1px]"
                :class="colors[bar.status]"
                :title="tooltip(bar)"
            />
        </div>
        <div class="mt-1 text-xs text-zinc-600 tabular-nums dark:text-zinc-400" aria-hidden="true">
            {{ uptimeLabel }}
        </div>
    </div>
</template>
