<script setup lang="ts">
import { Link } from '@inertiajs/vue3';

import AppLogo from '../components/AppLogo.vue';
</script>

<template>
    <div
        class="min-h-screen bg-zinc-100 text-zinc-900 selection:bg-emerald-200 dark:bg-zinc-950 dark:text-zinc-100 dark:scheme-dark dark:selection:bg-emerald-800"
    >
        <header class="border-b border-zinc-200 dark:border-zinc-800">
            <div class="mx-auto flex h-14 max-w-5xl items-center gap-8 px-6">
                <Link href="/monitors" class="focus-ring flex items-center gap-2.5 rounded-sm">
                    <AppLogo class="size-5 text-emerald-600 dark:text-emerald-400" />
                    <span class="text-sm font-semibold tracking-tight">monitor-uptime</span>
                </Link>

                <nav class="flex items-center gap-6 text-sm">
                    <Link
                        href="/monitors"
                        class="focus-ring rounded-sm transition-colors duration-150"
                        :class="
                            $page.url.startsWith('/monitors')
                                ? 'font-medium text-zinc-900 dark:text-zinc-100'
                                : 'text-zinc-600 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100'
                        "
                    >
                        Monitors
                    </Link>
                </nav>

                <Link
                    href="/logout"
                    method="post"
                    as="button"
                    class="focus-ring ml-auto cursor-pointer rounded-sm text-sm text-zinc-600 transition-colors duration-150 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100"
                >
                    Log out
                </Link>
            </div>
        </header>

        <main class="mx-auto max-w-5xl px-6 py-8">
            <slot />
        </main>
    </div>
</template>

<style scoped>
@reference '../../css/app.css';

.focus-ring {
    @apply focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-600;
}
</style>
