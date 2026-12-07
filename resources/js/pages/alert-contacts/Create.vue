<script setup lang="ts">
import { Head, Link } from '@inertiajs/vue3';

import AlertContactForm from '../../components/AlertContactForm.vue';
import AppLayout from '../../layouts/AppLayout.vue';

defineOptions({ layout: AppLayout });

defineProps<{ telegram_ready: boolean }>();
</script>

<template>
    <Head title="Add alert contact" />

    <Link
        href="/alert-contacts"
        class="text-sm text-zinc-600 hover:text-zinc-900 focus-visible:underline focus-visible:outline-none dark:text-zinc-400 dark:hover:text-zinc-100"
    >
        <span aria-hidden="true">←</span> Alert contacts
    </Link>

    <h1 class="mt-2 text-2xl font-semibold tracking-tight">Add alert contact</h1>

    <AlertContactForm class="mt-6" :telegram-ready="telegram_ready" />
</template>
