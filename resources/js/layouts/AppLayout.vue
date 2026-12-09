<script setup lang="ts">
import { Link, router } from '@inertiajs/vue3';
import { onUnmounted, ref } from 'vue';

import AppLogo from '../components/AppLogo.vue';
import type { Toast } from '../types/alert-contact';

const toast = ref<Toast | null>(null);
let hideTimer: ReturnType<typeof setTimeout> | undefined;

function hideToast() {
    clearTimeout(hideTimer);
    toast.value = null;
}

const stopListening = router.on('flash', (event) => {
    const flashed = event.detail.flash.toast as Toast | undefined;

    if (!flashed) {
        return;
    }

    clearTimeout(hideTimer);
    toast.value = flashed;
    hideTimer = setTimeout(hideToast, flashed.kind === 'error' ? 10000 : 5000);
});

onUnmounted(() => {
    stopListening();
    clearTimeout(hideTimer);
});
</script>

<template>
    <div
        class="min-h-screen bg-zinc-100 text-zinc-900 selection:bg-emerald-200 dark:bg-zinc-950 dark:text-zinc-100 dark:scheme-dark dark:selection:bg-emerald-800"
    >
        <header class="border-b border-zinc-200 dark:border-zinc-800">
            <div class="mx-auto flex h-14 max-w-5xl items-center gap-5 px-6 sm:gap-8">
                <Link
                    href="/monitors"
                    aria-label="monitor-uptime"
                    class="focus-ring flex items-center gap-2.5 rounded-sm"
                >
                    <AppLogo class="size-5 text-emerald-600 dark:text-emerald-400" />
                    <span class="hidden text-sm font-semibold tracking-tight whitespace-nowrap sm:inline"
                        >monitor-uptime</span
                    >
                </Link>

                <nav
                    class="-my-1 flex min-w-0 items-center gap-4 overflow-x-auto px-0.5 py-1 text-sm whitespace-nowrap [scrollbar-width:none] sm:gap-6"
                >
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
                    <Link
                        href="/monitor-groups"
                        class="focus-ring rounded-sm transition-colors duration-150"
                        :class="
                            $page.url.startsWith('/monitor-groups')
                                ? 'font-medium text-zinc-900 dark:text-zinc-100'
                                : 'text-zinc-600 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100'
                        "
                    >
                        Groups
                    </Link>
                    <Link
                        href="/alert-contacts"
                        class="focus-ring rounded-sm transition-colors duration-150"
                        :class="
                            $page.url.startsWith('/alert-contacts')
                                ? 'font-medium text-zinc-900 dark:text-zinc-100'
                                : 'text-zinc-600 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100'
                        "
                    >
                        Alert contacts
                    </Link>
                    <Link
                        href="/status-pages"
                        class="focus-ring rounded-sm transition-colors duration-150"
                        :class="
                            $page.url.startsWith('/status-pages')
                                ? 'font-medium text-zinc-900 dark:text-zinc-100'
                                : 'text-zinc-600 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100'
                        "
                    >
                        Status pages
                    </Link>
                    <Link
                        href="/maintenance-windows"
                        class="focus-ring rounded-sm transition-colors duration-150"
                        :class="
                            $page.url.startsWith('/maintenance-windows')
                                ? 'font-medium text-zinc-900 dark:text-zinc-100'
                                : 'text-zinc-600 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100'
                        "
                    >
                        Maintenance
                    </Link>
                    <Link
                        href="/api-keys"
                        class="focus-ring rounded-sm transition-colors duration-150"
                        :class="
                            $page.url.startsWith('/api-keys')
                                ? 'font-medium text-zinc-900 dark:text-zinc-100'
                                : 'text-zinc-600 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100'
                        "
                    >
                        API keys
                    </Link>
                </nav>

                <Link
                    href="/logout"
                    method="post"
                    as="button"
                    class="focus-ring ml-auto shrink-0 cursor-pointer whitespace-nowrap rounded-sm text-sm text-zinc-600 transition-colors duration-150 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-zinc-100"
                >
                    Log out
                </Link>
            </div>
        </header>

        <main class="mx-auto max-w-5xl px-6 py-8">
            <slot />
        </main>

        <div
            class="pointer-events-none fixed inset-x-0 bottom-0 flex justify-center p-4 sm:justify-end sm:p-6"
            aria-live="polite"
        >
            <Transition
                enter-from-class="translate-y-2 opacity-0"
                enter-active-class="transition duration-200 ease-out"
                leave-to-class="opacity-0"
                leave-active-class="transition duration-150 ease-in"
            >
                <div
                    v-if="toast"
                    :role="toast.kind === 'error' ? 'alert' : 'status'"
                    class="pointer-events-auto flex max-w-md items-start gap-3 rounded-lg border bg-white px-4 py-3 text-sm shadow-lg shadow-zinc-950/10 dark:bg-zinc-900"
                    :class="
                        toast.kind === 'error'
                            ? 'border-red-300 dark:border-red-900'
                            : 'border-zinc-200 dark:border-zinc-800'
                    "
                >
                    <span
                        class="mt-1.5 size-2 shrink-0 rounded-full"
                        :class="toast.kind === 'error' ? 'bg-red-600' : 'bg-emerald-600'"
                        aria-hidden="true"
                    />
                    <p class="min-w-0 break-words">{{ toast.message }}</p>
                    <button
                        type="button"
                        class="focus-ring -mr-1 cursor-pointer rounded-sm px-1 text-zinc-500 hover:text-zinc-900 dark:hover:text-zinc-100"
                        aria-label="Dismiss"
                        @click="hideToast"
                    >
                        <span aria-hidden="true">×</span>
                    </button>
                </div>
            </Transition>
        </div>
    </div>
</template>

<style scoped>
@reference '../../css/app.css';

.focus-ring {
    @apply focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-600;
}
</style>
