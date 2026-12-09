<script setup lang="ts">
import { Head, Link } from '@inertiajs/vue3';

import MaintenanceWindowForm from '../../components/MaintenanceWindowForm.vue';
import AppLayout from '../../layouts/AppLayout.vue';
import type { Monitor } from '../../types/monitor';

defineOptions({ layout: AppLayout });

defineProps<{ monitors: Monitor[] }>();
</script>

<template>
    <Head title="Add maintenance window" />

    <Link
        href="/maintenance-windows"
        class="text-sm text-zinc-600 hover:text-zinc-900 focus-visible:underline focus-visible:outline-none dark:text-zinc-400 dark:hover:text-zinc-100"
    >
        <span aria-hidden="true">←</span> Maintenance
    </Link>

    <h1 class="mt-2 text-2xl font-semibold tracking-tight">Add maintenance window</h1>

    <MaintenanceWindowForm class="mt-6" :monitors="monitors" />
</template>
