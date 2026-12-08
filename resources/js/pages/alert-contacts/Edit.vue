<script setup lang="ts">
import { Head, Link } from '@inertiajs/vue3';

import AlertContactForm from '../../components/AlertContactForm.vue';
import { useCopy } from '../../composables/useCopy';
import AppLayout from '../../layouts/AppLayout.vue';
import type { AlertContact } from '../../types/alert-contact';

defineOptions({ layout: AppLayout });

defineProps<{ contact: AlertContact; secret: string | null; telegram_ready: boolean }>();

const { copied, copy, label, announcement } = useCopy('signing-secret');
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

    <section
        v-if="secret"
        aria-labelledby="signing-secret-title"
        class="mt-6 max-w-xl rounded-lg border border-zinc-200 bg-white px-5 py-4 dark:border-zinc-800 dark:bg-zinc-900"
    >
        <h2 id="signing-secret-title" class="text-base font-semibold">Signing secret</h2>
        <p class="mt-1 text-sm text-zinc-600 dark:text-zinc-400">
            Each request carries an
            <code class="font-mono text-[0.8125rem]">X-Monitor-Uptime-Signature: sha256=…</code>
            header: the HMAC-SHA256 of the raw body with this secret. Check it before acting on a request, so nobody
            else can trigger your agent.
        </p>

        <div class="mt-3 flex items-center gap-2">
            <code
                id="signing-secret"
                class="min-w-0 flex-1 truncate rounded-md border border-zinc-200 bg-zinc-50 px-3 py-2 font-mono text-[0.8125rem] dark:border-zinc-800 dark:bg-zinc-950"
                >{{ secret }}</code
            >
            <button type="button" class="btn btn-secondary shrink-0" @click="copy">
                {{ label }}
            </button>
        </div>
        <p
            class="mt-2 min-h-5 text-sm text-zinc-600 dark:text-zinc-400"
            :class="{ 'sr-only': copied !== false }"
            aria-live="polite"
        >
            {{ announcement }}
        </p>
    </section>
</template>
