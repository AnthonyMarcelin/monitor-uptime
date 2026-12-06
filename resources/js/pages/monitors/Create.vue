<script setup lang="ts">
import { Head } from '@inertiajs/vue3';

import MonitorForm from '../../components/MonitorForm.vue';
import AppLayout from '../../layouts/AppLayout.vue';

defineOptions({ layout: AppLayout });
</script>

<template>
    <Head title="Add monitor" />

    <h1 class="text-2xl font-semibold tracking-tight">Add monitor</h1>

    <MonitorForm class="mt-6" />
</template>
