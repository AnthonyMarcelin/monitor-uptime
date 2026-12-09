<script setup lang="ts">
import AppLogo from '../components/AppLogo.vue';
</script>

<template>
    <div
        class="flex min-h-screen flex-col bg-zinc-100 text-zinc-900 selection:bg-emerald-200 dark:bg-zinc-950 dark:text-zinc-100 dark:scheme-dark dark:selection:bg-emerald-800"
    >
        <main class="mx-auto w-full max-w-3xl flex-1 px-4 py-10 sm:px-6 sm:py-14">
            <slot />
        </main>

        <footer class="flex items-center justify-center gap-2 px-6 pb-8 text-xs text-zinc-500">
            <AppLogo class="size-3.5 text-zinc-400 dark:text-zinc-600" />
            Monitored with monitor-uptime
        </footer>
    </div>
</template>
