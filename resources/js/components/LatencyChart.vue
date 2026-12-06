<script setup lang="ts">
import { computed, ref } from 'vue';

import { formatRange } from '../lib/format';
import type { Bar, Latency, LatencyPeriod } from '../types/monitor';

const props = defineProps<{ latency: Latency; loading: boolean }>();

const emit = defineEmits<{ changePeriod: [period: LatencyPeriod] }>();

const WIDTH = 1000;
const HEIGHT = 200;

const periods: { value: LatencyPeriod; label: string }[] = [
    { value: '1h', label: '1 h' },
    { value: '24h', label: '24 h' },
    { value: '7d', label: '7 d' },
    { value: '30d', label: '30 d' },
];

const points = computed(() => props.latency.points);
const step = computed(() => WIDTH / Math.max(points.value.length, 1));
const hasData = computed(() => points.value.some((point) => point.latency_ms !== null));

function niceCeiling(value: number): number {
    if (value <= 0) {
        return 100;
    }

    const magnitude = 10 ** Math.floor(Math.log10(value));

    for (const factor of [1, 2, 2.5, 5, 10]) {
        if (factor * magnitude >= value) {
            return factor * magnitude;
        }
    }

    return 10 * magnitude;
}

const max = computed(() => niceCeiling(Math.max(0, ...points.value.map((point) => point.latency_ms ?? 0))));

function x(index: number): number {
    return (index + 0.5) * step.value;
}

function y(latency: number): number {
    return HEIGHT - (latency / max.value) * HEIGHT;
}

const line = computed(() => {
    let path = '';
    let drawing = false;

    points.value.forEach((point, index) => {
        if (point.latency_ms === null) {
            drawing = false;
            return;
        }

        path += `${drawing ? 'L' : 'M'}${x(index).toFixed(1)},${y(point.latency_ms).toFixed(1)} `;
        drawing = true;
    });

    return path.trim();
});

const isolated = computed(() =>
    points.value
        .map((point, index) => ({ point, index }))
        .filter(
            ({ point, index }) =>
                point.latency_ms !== null &&
                (points.value[index - 1]?.latency_ms ?? null) === null &&
                (points.value[index + 1]?.latency_ms ?? null) === null,
        ),
);

const downIndexes = computed(() => points.value.flatMap((point, index) => (point.status === 'down' ? [index] : [])));

const ticks = computed(() => [max.value, max.value / 2, 0]);

function axisLabel(point: Bar): string {
    const date = new Date(point.starts_at);

    if (props.latency.period === '1h' || props.latency.period === '24h') {
        return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
    }

    return date.toLocaleDateString([], { month: 'short', day: 'numeric' });
}

const axis = computed(() => {
    const count = points.value.length;

    if (count === 0) {
        return [];
    }

    return [0, 0.25, 0.5, 0.75, 1].map((fraction) => {
        const index = Math.round(fraction * (count - 1));

        return { index, label: axisLabel(points.value[index]) };
    });
});

const hovered = ref<number | null>(null);

function track(event: MouseEvent) {
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    const index = Math.floor(((event.clientX - box.left) / box.width) * points.value.length);

    hovered.value = Math.min(Math.max(index, 0), points.value.length - 1);
}

const hoveredPoint = computed(() => (hovered.value === null ? null : points.value[hovered.value]));

const summary = computed(() => {
    const { average_ms, min_ms, max_ms } = props.latency;

    if (average_ms === null) {
        return 'No response times in this period';
    }

    return `Average ${average_ms} ms, minimum ${min_ms} ms, maximum ${max_ms} ms`;
});
</script>

<template>
    <section class="rounded-lg border border-zinc-200 bg-white px-5 py-4 dark:border-zinc-800 dark:bg-zinc-900">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <div class="flex items-baseline gap-5">
                <h2 class="text-base font-semibold">Response time</h2>
                <dl class="flex gap-4 text-sm text-zinc-600 tabular-nums dark:text-zinc-400">
                    <div class="flex gap-1">
                        <dt>Avg</dt>
                        <dd class="font-medium text-zinc-900 dark:text-zinc-100">{{ latency.average_ms ?? '–' }} ms</dd>
                    </div>
                    <div class="flex gap-1">
                        <dt>Min</dt>
                        <dd class="font-medium text-zinc-900 dark:text-zinc-100">{{ latency.min_ms ?? '–' }} ms</dd>
                    </div>
                    <div class="flex gap-1">
                        <dt>Max</dt>
                        <dd class="font-medium text-zinc-900 dark:text-zinc-100">{{ latency.max_ms ?? '–' }} ms</dd>
                    </div>
                </dl>
            </div>

            <div
                role="group"
                aria-label="Period"
                class="inline-flex self-start rounded-md border border-zinc-300 p-0.5 dark:border-zinc-700"
            >
                <button
                    v-for="period in periods"
                    :key="period.value"
                    type="button"
                    class="h-7 cursor-pointer rounded px-2.5 text-xs font-medium transition-colors duration-150 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-600"
                    :class="
                        latency.period === period.value
                            ? 'bg-zinc-900 text-white dark:bg-zinc-100 dark:text-zinc-900'
                            : 'text-zinc-600 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100'
                    "
                    :aria-pressed="latency.period === period.value"
                    @click="emit('changePeriod', period.value)"
                >
                    {{ period.label }}
                </button>
            </div>
        </div>

        <div
            v-if="!hasData"
            class="mt-4 flex h-48 items-center justify-center text-sm text-zinc-600 dark:text-zinc-400"
        >
            No response times in this period.
        </div>

        <div v-else class="mt-4 flex gap-3 transition-opacity duration-150" :class="{ 'opacity-50': loading }">
            <div
                class="flex h-48 w-12 shrink-0 flex-col justify-between text-right text-xs text-zinc-500 tabular-nums"
                aria-hidden="true"
            >
                <span v-for="tick in ticks" :key="tick" class="-my-1.5">{{ tick }} ms</span>
            </div>

            <div class="min-w-0 flex-1">
                <div class="relative h-48" @mousemove="track" @mouseleave="hovered = null">
                    <svg
                        :viewBox="`0 0 ${WIDTH} ${HEIGHT}`"
                        preserveAspectRatio="none"
                        class="size-full overflow-visible"
                        role="img"
                        :aria-label="summary"
                    >
                        <line
                            v-for="tick in ticks"
                            :key="tick"
                            x1="0"
                            :x2="WIDTH"
                            :y1="y(tick)"
                            :y2="y(tick)"
                            class="stroke-zinc-200 dark:stroke-zinc-800"
                            vector-effect="non-scaling-stroke"
                        />
                        <rect
                            v-for="index in downIndexes"
                            :key="`down-${index}`"
                            :x="index * step"
                            y="0"
                            :width="step"
                            :height="HEIGHT"
                            class="fill-red-500/15"
                        />
                        <path
                            :d="line"
                            fill="none"
                            class="stroke-emerald-600 dark:stroke-emerald-400"
                            stroke-width="1.75"
                            stroke-linejoin="round"
                            stroke-linecap="round"
                            vector-effect="non-scaling-stroke"
                        />
                        <line
                            v-for="{ index } in isolated"
                            :key="`dot-${index}`"
                            :x1="x(index)"
                            :x2="x(index)"
                            :y1="y(points[index].latency_ms ?? 0)"
                            :y2="y(points[index].latency_ms ?? 0)"
                            class="stroke-emerald-600 dark:stroke-emerald-400"
                            stroke-width="4"
                            stroke-linecap="round"
                            vector-effect="non-scaling-stroke"
                        />
                        <line
                            v-if="hovered !== null"
                            :x1="x(hovered)"
                            :x2="x(hovered)"
                            y1="0"
                            :y2="HEIGHT"
                            class="stroke-zinc-400 dark:stroke-zinc-500"
                            vector-effect="non-scaling-stroke"
                        />
                    </svg>

                    <div
                        v-if="hoveredPoint && hovered !== null"
                        class="pointer-events-none absolute top-0 z-10 rounded-md border border-zinc-200 bg-white px-2.5 py-1.5 text-xs whitespace-nowrap shadow-sm dark:border-zinc-700 dark:bg-zinc-800"
                        :class="hovered < points.length / 2 ? 'ml-3' : '-ml-3 -translate-x-full'"
                        :style="{ left: `${((hovered + 0.5) / points.length) * 100}%` }"
                        aria-hidden="true"
                    >
                        <div class="text-zinc-600 dark:text-zinc-400">{{ formatRange(hoveredPoint) }}</div>
                        <div class="mt-0.5 font-medium tabular-nums">
                            <span v-if="hoveredPoint.status === 'down'" class="text-red-700 dark:text-red-400"
                                >Down</span
                            >
                            <span v-else-if="hoveredPoint.latency_ms === null">No data</span>
                            <span v-else>{{ hoveredPoint.latency_ms }} ms</span>
                        </div>
                    </div>
                </div>

                <div class="relative mt-2 h-4 text-xs text-zinc-500" aria-hidden="true">
                    <span
                        v-for="(tick, position) in axis"
                        :key="tick.index"
                        class="absolute whitespace-nowrap"
                        :class="
                            position === 0
                                ? ''
                                : position === axis.length - 1
                                  ? '-translate-x-full'
                                  : '-translate-x-1/2'
                        "
                        :style="{ left: `${((tick.index + 0.5) / points.length) * 100}%` }"
                    >
                        {{ tick.label }}
                    </span>
                </div>
            </div>
        </div>
    </section>
</template>
