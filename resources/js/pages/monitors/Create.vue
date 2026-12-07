<script setup lang="ts">
import { Head, Link } from '@inertiajs/vue3';

import MonitorForm from '../../components/MonitorForm.vue';
import AppLayout from '../../layouts/AppLayout.vue';
import type { AlertContact } from '../../types/alert-contact';
import type { MonitorGroup } from '../../types/monitor-group';

defineOptions({ layout: AppLayout });

defineProps<{ contacts: AlertContact[]; groups: MonitorGroup[] }>();
</script>

<template>
    <Head title="Add monitor" />

    <Link
        href="/monitors"
        class="text-sm text-zinc-600 hover:text-zinc-900 focus-visible:underline focus-visible:outline-none dark:text-zinc-400 dark:hover:text-zinc-100"
    >
        <span aria-hidden="true">←</span> Monitors
    </Link>

    <h1 class="mt-2 text-2xl font-semibold tracking-tight">Add monitor</h1>

    <MonitorForm class="mt-6" :contacts="contacts" :groups="groups" />
</template>
