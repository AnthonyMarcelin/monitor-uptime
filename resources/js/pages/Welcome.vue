<script setup lang="ts">
import laravel from '../../images/laravel.svg';
import { Link } from '@inertiajs/vue3'


defineProps<{
    laravelVersion: string;
}>();
</script>

<template>
    <div class="flex min-h-screen flex-col items-center justify-center gap-6 bg-white text-[#706f6c]">
        <h1 class="text-2xl font-medium text-[#1b1b18]">monitor-uptime</h1>
        <img :src="laravel" alt="Laravel" class="h-6 w-auto opacity-65" />
        <p class="text-sm">Laravel for Rust v{{ laravelVersion }}</p>

      <Link href="/logout" method="post" as="button">Logout</Link>
    </div>
</template>
