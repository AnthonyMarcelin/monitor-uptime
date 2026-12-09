<script setup lang="ts">
import { Head, Link } from '@inertiajs/vue3';

import StatusPageForm from '../../components/StatusPageForm.vue';
import AppLayout from '../../layouts/AppLayout.vue';
import type { Monitor } from '../../types/monitor';
import type { StatusPage } from '../../types/status-page';

defineOptions({ layout: AppLayout });

defineProps<{
    page: StatusPage;
    monitors: Monitor[];
    monitor_ids: number[];
}>();
</script>

<template>
    <Head title="Edit status page" />

    <Link
        href="/status-pages"
        class="text-sm text-zinc-600 hover:text-zinc-900 focus-visible:underline focus-visible:outline-none dark:text-zinc-400 dark:hover:text-zinc-100"
    >
        <span aria-hidden="true">←</span> Status pages
    </Link>

    <h1 class="mt-2 text-2xl font-semibold tracking-tight">Edit status page</h1>
    <p class="mt-1 text-sm text-zinc-600 dark:text-zinc-400">{{ page.name }}</p>

    <StatusPageForm class="mt-6" :page="page" :monitors="monitors" :monitor-ids="monitor_ids" />
</template>
