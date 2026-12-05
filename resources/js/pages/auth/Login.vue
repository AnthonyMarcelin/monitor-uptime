<script setup lang="ts">
import { Head, useForm } from '@inertiajs/vue3';

// Keys match the fields of the `Login` struct in src/http/handlers/auth.rs.
const form = useForm({
    email: '',
    password: '',
    remember: false,
});

function submit() {
    form.post('/login', {
        // Never keep a password in the field after a request, right or wrong.
        onFinish: () => form.reset('password'),
    });
}
</script>

<template>
    <Head title="Log in" />

    <main
        class="flex min-h-screen items-center justify-center bg-zinc-100 px-6 py-12 text-zinc-900 selection:bg-emerald-200 dark:bg-zinc-950 dark:text-zinc-100 dark:scheme-dark dark:selection:bg-emerald-800"
    >
        <div class="w-full max-w-sm">
            <div class="mb-8 flex items-center gap-2.5">
                <svg class="size-5 text-emerald-600 dark:text-emerald-400" viewBox="0 0 20 20" fill="none" aria-hidden="true">
                    <circle cx="10" cy="10" r="8.25" stroke="currentColor" stroke-width="1.5" opacity="0.35" />
                    <circle cx="10" cy="10" r="3.5" fill="currentColor" />
                </svg>
                <span class="text-sm font-semibold tracking-tight">monitor-uptime</span>
            </div>

            <h1 class="text-2xl font-semibold tracking-tight">Log in</h1>
            <p class="mt-1.5 text-sm text-zinc-600 dark:text-zinc-400">Use the account created with <code class="font-mono text-[0.8125rem]">user:create</code>.</p>

            <form class="mt-8 space-y-5" novalidate @submit.prevent="submit">
                <div>
                    <label for="email" class="block text-sm font-medium">Email address</label>
                    <input
                        id="email"
                        v-model="form.email"
                        type="email"
                        autocomplete="username"
                        autofocus
                        required
                        :aria-invalid="form.errors.email ? 'true' : undefined"
                        aria-describedby="email-error"
                        class="field"
                        :class="{ 'field-invalid': form.errors.email }"
                    />
                    <p v-if="form.errors.email" id="email-error" class="mt-2 text-sm text-red-700 dark:text-red-400">
                        {{ form.errors.email }}
                    </p>
                </div>

                <div>
                    <label for="password" class="block text-sm font-medium">Password</label>
                    <input
                        id="password"
                        v-model="form.password"
                        type="password"
                        autocomplete="current-password"
                        required
                        :aria-invalid="form.errors.password ? 'true' : undefined"
                        aria-describedby="password-error"
                        class="field"
                        :class="{ 'field-invalid': form.errors.password }"
                    />
                    <p v-if="form.errors.password" id="password-error" class="mt-2 text-sm text-red-700 dark:text-red-400">
                        {{ form.errors.password }}
                    </p>
                </div>

                <label class="flex w-fit cursor-pointer items-center gap-2.5 text-sm text-zinc-700 dark:text-zinc-300">
                    <input
                        v-model="form.remember"
                        type="checkbox"
                        class="size-4 rounded border-zinc-300 accent-emerald-600 dark:accent-emerald-500"
                    />
                    Keep me signed in
                </label>

                <button
                    type="submit"
                    :disabled="form.processing"
                    class="flex h-10 w-full items-center justify-center rounded-md bg-emerald-700 text-sm font-medium text-white shadow-sm shadow-emerald-950/20 transition-colors duration-150 hover:bg-emerald-800 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-emerald-600 active:bg-emerald-900 disabled:cursor-wait disabled:opacity-60 dark:bg-emerald-600 dark:hover:bg-emerald-500 dark:active:bg-emerald-700"
                >
                    {{ form.processing ? 'Signing in…' : 'Log in' }}
                </button>
            </form>
        </div>
    </main>
</template>

<style scoped>
@reference '../../../css/app.css';

.field {
    @apply mt-2 block h-10 w-full rounded-md border border-zinc-300 bg-white px-3 text-sm text-zinc-900 caret-emerald-600 shadow-xs transition-colors duration-150 outline-none;
    @apply focus:border-emerald-600 focus:ring-3 focus:ring-emerald-600/20;
    @apply dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100 dark:caret-emerald-400 dark:focus:border-emerald-500 dark:focus:ring-emerald-500/25;
}

.field-invalid {
    @apply border-red-600 focus:border-red-600 focus:ring-red-600/20 dark:border-red-500 dark:focus:border-red-500 dark:focus:ring-red-500/25;
}
</style>
