<script setup lang="ts">
import { Head, Link } from '@inertiajs/vue3';

import MonitorForm from '../../components/MonitorForm.vue';
import AppLayout from '../../layouts/AppLayout.vue';
import type { AlertContact } from '../../types/alert-contact';
import type { Monitor } from '../../types/monitor';

defineOptions({ layout: AppLayout });

defineProps<{
    monitor: Monitor;
    contacts: AlertContact[];
    alert_contact_ids: number[];
}>();
</script>

<template>
    <Head title="Edit monitor" />

    <Link
        href="/monitors"
        class="text-sm text-zinc-600 hover:text-zinc-900 focus-visible:underline focus-visible:outline-none dark:text-zinc-400 dark:hover:text-zinc-100"
    >
        <span aria-hidden="true">←</span> Monitors
    </Link>

    <h1 class="mt-2 text-2xl font-semibold tracking-tight">Edit monitor</h1>
    <p class="mt-1 text-sm text-zinc-600 dark:text-zinc-400">{{ monitor.name }}</p>

    <MonitorForm class="mt-6" :monitor="monitor" :contacts="contacts" :alert-contact-ids="alert_contact_ids" />
</template>
