<script setup lang="ts">
import { Head } from '@inertiajs/vue3';

import MonitorForm from '../../components/MonitorForm.vue';
import AppLayout from '../../layouts/AppLayout.vue';
import type { Monitor } from '../../types/monitor';

defineOptions({ layout: AppLayout });

defineProps<{ monitor: Monitor }>();
</script>

<template>
    <Head title="Edit monitor" />

    <h1 class="text-2xl font-semibold tracking-tight">Edit monitor</h1>

    <MonitorForm class="mt-6" :monitor="monitor" />
</template>
