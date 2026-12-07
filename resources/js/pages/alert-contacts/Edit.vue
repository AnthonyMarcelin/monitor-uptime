<script setup lang="ts">
import { Head, Link } from '@inertiajs/vue3';

import AlertContactForm from '../../components/AlertContactForm.vue';
import AppLayout from '../../layouts/AppLayout.vue';
import type { AlertContact } from '../../types/alert-contact';

defineOptions({ layout: AppLayout });

defineProps<{ contact: AlertContact; telegram_ready: boolean }>();
</script>

<template>
    <Head title="Edit alert contact" />

    <Link
        href="/alert-contacts"
        class="text-sm text-zinc-600 hover:text-zinc-900 focus-visible:underline focus-visible:outline-none dark:text-zinc-400 dark:hover:text-zinc-100"
    >
        <span aria-hidden="true">←</span> Alert contacts
    </Link>

    <h1 class="mt-2 text-2xl font-semibold tracking-tight">Edit alert contact</h1>
    <p class="mt-1 text-sm text-zinc-600 dark:text-zinc-400">{{ contact.name }}</p>

    <AlertContactForm class="mt-6" :contact="contact" :telegram-ready="telegram_ready" />
</template>
