<script setup lang="ts">
import { Link, useForm } from '@inertiajs/vue3';
import { computed } from 'vue';

import type { AlertContact } from '../types/alert-contact';
import { dnsRecordLabels } from '../lib/monitor';
import type { DnsRecordType, Monitor, MonitorKind } from '../types/monitor';
import type { MonitorGroup } from '../types/monitor-group';

const props = defineProps<{
    monitor?: Monitor;
    contacts: AlertContact[];
    groups: MonitorGroup[];
    alertContactIds?: number[];
}>();

const form = useForm({
    name: props.monitor?.name ?? '',
    group_id: props.monitor?.group_id ?? (null as number | null),
    kind: props.monitor?.kind ?? ('http' as MonitorKind),
    url: props.monitor?.url ?? '',
    host: props.monitor?.host ?? '',
    port: props.monitor?.port ?? ('' as number | ''),
    dns_record_type: props.monitor?.dns_record_type ?? ('a' as DnsRecordType),
    dns_expected: props.monitor?.dns_expected ?? '',
    interval_seconds: props.monitor?.interval_seconds ?? 300,
    grace_seconds: props.monitor?.grace_seconds ?? 300,
    timeout_seconds: props.monitor?.timeout_seconds ?? 30,
    status_code_min: props.monitor?.status_code_min ?? 200,
    status_code_max: props.monitor?.status_code_max ?? 299,
    follow_redirects: props.monitor?.follow_redirects ?? true,
    check_ssl: props.monitor?.check_ssl ?? true,
    check_domain: props.monitor?.check_domain ?? true,
    down_confirmations: props.monitor?.down_confirmations ?? 2,
    required_keyword: props.monitor?.required_keyword ?? '',
    forbidden_keyword: props.monitor?.forbidden_keyword ?? '',
    min_body_bytes: props.monitor?.min_body_bytes ?? '',
    repository: props.monitor?.repository ?? '',
    agent_notes: props.monitor?.agent_notes ?? '',
    alert_contact_ids:
        props.alertContactIds ?? props.contacts.filter((contact) => contact.enabled).map((contact) => contact.id),
});

const contactsError = computed(
    () => Object.entries(form.errors).find(([field]) => field.startsWith('alert_contact_ids'))?.[1],
);

const kinds: { value: MonitorKind; label: string; description: string }[] = [
    { value: 'http', label: 'HTTP(S)', description: 'We request a URL and check the response.' },
    { value: 'port', label: 'Port', description: 'We open a TCP connection to a host.' },
    { value: 'ping', label: 'Ping', description: 'We send an ICMP echo and wait for the reply.' },
    { value: 'dns', label: 'DNS', description: 'We query a DNS record and compare the answer.' },
    { value: 'heartbeat', label: 'Heartbeat', description: 'Your cron job pings us. Silence means down.' },
];

const isHttp = computed(() => form.kind === 'http');
const isPort = computed(() => form.kind === 'port');
const isDns = computed(() => form.kind === 'dns');
const hasHost = computed(() => form.kind === 'port' || form.kind === 'ping' || form.kind === 'dns');

const hostPlaceholders: Partial<Record<MonitorKind, string>> = {
    port: 'db.example.com',
    ping: 'nas.example.com',
    dns: 'example.com',
};

const dnsPlaceholders: Record<DnsRecordType, string> = {
    a: '93.184.216.34',
    aaaa: '2606:2800:220:1:248:1893:25c8:1946',
    cname: 'example.netlify.app',
    mx: '10 mail.example.com\n20 backup.example.com',
    ns: 'ns1.example.com\nns2.example.com',
    txt: 'v=spf1 include:_spf.example.com ~all',
};

const dnsPlaceholder = computed(() => dnsPlaceholders[form.dns_record_type]);
const isHeartbeat = computed(() => form.kind === 'heartbeat');

const commonPorts = [
    { port: 22, label: 'SSH' },
    { port: 587, label: 'SMTP' },
    { port: 3306, label: 'MySQL' },
    { port: 5432, label: 'PostgreSQL' },
    { port: 6379, label: 'Redis' },
];

const intervalPresets = [
    { seconds: 30, label: '30 seconds' },
    { seconds: 60, label: '1 minute' },
    { seconds: 300, label: '5 minutes' },
    { seconds: 600, label: '10 minutes' },
    { seconds: 900, label: '15 minutes' },
    { seconds: 1800, label: '30 minutes' },
    { seconds: 3600, label: '1 hour' },
    { seconds: 21600, label: '6 hours' },
    { seconds: 43200, label: '12 hours' },
    { seconds: 86400, label: '24 hours' },
];

const intervalOptions = computed(() => {
    const stored = props.monitor?.interval_seconds;

    if (stored === undefined || intervalPresets.some((preset) => preset.seconds === stored)) {
        return intervalPresets;
    }

    return [...intervalPresets, { seconds: stored, label: `${stored} seconds` }].sort((a, b) => a.seconds - b.seconds);
});

const gracePresets = [
    { seconds: 0, label: 'None' },
    { seconds: 60, label: '1 minute' },
    { seconds: 300, label: '5 minutes' },
    { seconds: 600, label: '10 minutes' },
    { seconds: 900, label: '15 minutes' },
    { seconds: 1800, label: '30 minutes' },
    { seconds: 3600, label: '1 hour' },
];

const graceOptions = computed(() => {
    const stored = props.monitor?.grace_seconds;

    if (stored === undefined || gracePresets.some((preset) => preset.seconds === stored)) {
        return gracePresets;
    }

    return [...gracePresets, { seconds: stored, label: `${stored} seconds` }].sort((a, b) => a.seconds - b.seconds);
});

const confirmationOptions = [1, 2, 3, 4, 5];

function submit() {
    if (props.monitor) {
        form.put(`/monitors/${props.monitor.id}`);
    } else {
        form.post('/monitors');
    }
}
</script>

<template>
    <form
        class="max-w-xl rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900"
        novalidate
        @submit.prevent="submit"
    >
        <fieldset class="p-6">
            <legend class="text-sm font-semibold">Type</legend>
            <div class="mt-3 grid gap-2 sm:grid-cols-2">
                <label
                    v-for="kind in kinds"
                    :key="kind.value"
                    class="flex cursor-pointer gap-3 rounded-md border px-3.5 py-3 transition-colors duration-150 has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-emerald-600"
                    :class="
                        form.kind === kind.value
                            ? 'border-emerald-600 bg-emerald-50/60 dark:border-emerald-500 dark:bg-emerald-950/30'
                            : 'border-zinc-300 hover:bg-zinc-50 dark:border-zinc-700 dark:hover:bg-zinc-800/50'
                    "
                >
                    <input
                        v-model="form.kind"
                        type="radio"
                        name="kind"
                        :value="kind.value"
                        class="mt-0.5 size-4 accent-emerald-600 focus-visible:outline-none dark:accent-emerald-500"
                    />
                    <span>
                        <span class="block text-sm font-medium">{{ kind.label }}</span>
                        <span class="block text-sm text-zinc-600 dark:text-zinc-400">{{ kind.description }}</span>
                    </span>
                </label>
            </div>
            <p v-if="form.errors.kind" class="mt-2 text-sm text-red-700 dark:text-red-400">
                {{ form.errors.kind }}
            </p>
        </fieldset>

        <fieldset class="space-y-5 border-t border-zinc-200 p-6 dark:border-zinc-800">
            <legend class="sr-only">Target</legend>
            <h2 class="text-sm font-semibold" aria-hidden="true">Target</h2>

            <div>
                <label for="name" class="block text-sm font-medium">Name</label>
                <input
                    id="name"
                    v-model="form.name"
                    type="text"
                    placeholder="Client website"
                    :autofocus="!monitor"
                    :aria-invalid="form.errors.name ? 'true' : undefined"
                    aria-describedby="name-error"
                    class="field"
                    :class="{ 'field-invalid': form.errors.name }"
                />
                <p v-if="form.errors.name" id="name-error" class="mt-2 text-sm text-red-700 dark:text-red-400">
                    {{ form.errors.name }}
                </p>
            </div>

            <div v-if="groups.length > 0">
                <div class="flex items-baseline justify-between gap-3">
                    <label for="group_id" class="block text-sm font-medium">Group</label>
                    <Link
                        href="/monitor-groups"
                        class="text-sm text-zinc-600 hover:text-zinc-900 hover:underline dark:text-zinc-400 dark:hover:text-zinc-100"
                    >
                        Manage groups
                    </Link>
                </div>
                <select
                    id="group_id"
                    v-model="form.group_id"
                    :aria-invalid="form.errors.group_id ? 'true' : undefined"
                    aria-describedby="group_id-error"
                    class="field"
                    :class="{ 'field-invalid': form.errors.group_id }"
                >
                    <option :value="null">No group</option>
                    <option v-for="group in groups" :key="group.id" :value="group.id">{{ group.name }}</option>
                </select>
                <p v-if="form.errors.group_id" id="group_id-error" class="mt-2 text-sm text-red-700 dark:text-red-400">
                    {{ form.errors.group_id }}
                </p>
            </div>

            <div v-if="isHttp">
                <label for="url" class="block text-sm font-medium">URL</label>
                <input
                    id="url"
                    v-model="form.url"
                    type="url"
                    placeholder="https://example.com"
                    autocomplete="off"
                    :aria-invalid="form.errors.url ? 'true' : undefined"
                    aria-describedby="url-error"
                    class="field font-mono"
                    :class="{ 'field-invalid': form.errors.url }"
                />
                <p v-if="form.errors.url" id="url-error" class="mt-2 text-sm text-red-700 dark:text-red-400">
                    {{ form.errors.url }}
                </p>
            </div>

            <div v-if="hasHost" class="grid gap-x-3 gap-y-5" :class="{ 'sm:grid-cols-[1fr_8rem]': isPort }">
                <div>
                    <label for="host" class="block text-sm font-medium">Host</label>
                    <input
                        id="host"
                        v-model="form.host"
                        type="text"
                        :placeholder="hostPlaceholders[form.kind]"
                        autocomplete="off"
                        spellcheck="false"
                        :aria-invalid="form.errors.host ? 'true' : undefined"
                        aria-describedby="host-help"
                        class="field font-mono"
                        :class="{ 'field-invalid': form.errors.host }"
                    />
                    <p
                        id="host-help"
                        class="mt-2 text-sm"
                        :class="
                            form.errors.host ? 'text-red-700 dark:text-red-400' : 'text-zinc-600 dark:text-zinc-400'
                        "
                    >
                        {{
                            form.errors.host ??
                            (isDns
                                ? 'The domain to query, without https://.'
                                : 'A domain name or an IP address, without https://.')
                        }}
                    </p>
                </div>

                <div v-if="isPort">
                    <label for="port" class="block text-sm font-medium">Port</label>
                    <input
                        id="port"
                        v-model.number="form.port"
                        type="number"
                        min="1"
                        max="65535"
                        placeholder="5432"
                        :aria-invalid="form.errors.port ? 'true' : undefined"
                        aria-describedby="port-error"
                        class="field font-mono tabular-nums"
                        :class="{ 'field-invalid': form.errors.port }"
                    />
                    <p v-if="form.errors.port" id="port-error" class="mt-2 text-sm text-red-700 dark:text-red-400">
                        {{ form.errors.port }}
                    </p>
                </div>

                <div v-if="isPort" class="flex flex-wrap items-center gap-1.5 sm:col-span-2">
                    <span class="mr-1 text-sm text-zinc-600 dark:text-zinc-400">Common:</span>
                    <button
                        v-for="common in commonPorts"
                        :key="common.port"
                        type="button"
                        class="btn btn-small btn-secondary gap-1.5"
                        :aria-pressed="form.port === common.port"
                        :class="{
                            'border-emerald-600 bg-emerald-50/60 dark:border-emerald-500 dark:bg-emerald-950/30':
                                form.port === common.port,
                        }"
                        @click="form.port = common.port"
                    >
                        {{ common.label }} <span class="font-mono text-zinc-500 tabular-nums">{{ common.port }}</span>
                    </button>
                </div>
            </div>

            <fieldset v-if="isDns">
                <legend class="block text-sm font-medium">Record type</legend>
                <div class="mt-1.5 flex flex-wrap gap-1.5">
                    <label
                        v-for="(label, value) in dnsRecordLabels"
                        :key="value"
                        class="btn btn-small btn-secondary min-w-14 cursor-pointer font-mono has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-emerald-600"
                        :class="{
                            'border-emerald-600 bg-emerald-50/60 dark:border-emerald-500 dark:bg-emerald-950/30':
                                form.dns_record_type === value,
                        }"
                    >
                        <input
                            v-model="form.dns_record_type"
                            type="radio"
                            name="dns_record_type"
                            :value="value"
                            class="sr-only"
                        />
                        {{ label }}
                    </label>
                </div>
                <p v-if="form.errors.dns_record_type" class="mt-2 text-sm text-red-700 dark:text-red-400">
                    {{ form.errors.dns_record_type }}
                </p>
            </fieldset>

            <div v-if="isDns">
                <label for="dns_expected" class="block text-sm font-medium">
                    Expected values <span class="font-normal text-zinc-500">(optional)</span>
                </label>
                <textarea
                    id="dns_expected"
                    v-model="form.dns_expected"
                    rows="3"
                    :placeholder="dnsPlaceholder"
                    autocomplete="off"
                    spellcheck="false"
                    :aria-invalid="form.errors.dns_expected ? 'true' : undefined"
                    aria-describedby="dns_expected-help"
                    class="field h-auto resize-y py-2 font-mono leading-6"
                    :class="{ 'field-invalid': form.errors.dns_expected }"
                />
                <p
                    id="dns_expected-help"
                    class="mt-2 text-sm"
                    :class="
                        form.errors.dns_expected ? 'text-red-700 dark:text-red-400' : 'text-zinc-600 dark:text-zinc-400'
                    "
                >
                    {{
                        form.errors.dns_expected ??
                        'One value per line. The monitor goes down when the answer differs. Leave empty to only check that a record exists.'
                    }}
                </p>
            </div>
        </fieldset>

        <fieldset class="space-y-5 border-t border-zinc-200 p-6 dark:border-zinc-800">
            <legend class="sr-only">Check</legend>
            <h2 class="text-sm font-semibold" aria-hidden="true">Check</h2>

            <div>
                <label for="interval_seconds" class="block text-sm font-medium">
                    {{ isHeartbeat ? 'Expect a ping every' : 'Check every' }}
                </label>
                <select
                    id="interval_seconds"
                    v-model.number="form.interval_seconds"
                    :aria-invalid="form.errors.interval_seconds ? 'true' : undefined"
                    aria-describedby="interval_seconds-help"
                    class="field"
                    :class="{ 'field-invalid': form.errors.interval_seconds }"
                >
                    <option v-for="option in intervalOptions" :key="option.seconds" :value="option.seconds">
                        {{ option.label }}
                    </option>
                </select>
                <p
                    v-if="form.errors.interval_seconds"
                    id="interval_seconds-help"
                    class="mt-2 text-sm text-red-700 dark:text-red-400"
                >
                    {{ form.errors.interval_seconds }}
                </p>
                <p
                    v-else-if="isHeartbeat"
                    id="interval_seconds-help"
                    class="mt-2 text-sm text-zinc-600 dark:text-zinc-400"
                >
                    How often your job runs.
                </p>
            </div>

            <div v-if="isHeartbeat">
                <label for="grace_seconds" class="block text-sm font-medium">Grace period</label>
                <select
                    id="grace_seconds"
                    v-model.number="form.grace_seconds"
                    :aria-invalid="form.errors.grace_seconds ? 'true' : undefined"
                    aria-describedby="grace_seconds-help"
                    class="field w-48"
                    :class="{ 'field-invalid': form.errors.grace_seconds }"
                >
                    <option v-for="option in graceOptions" :key="option.seconds" :value="option.seconds">
                        {{ option.label }}
                    </option>
                </select>
                <p
                    id="grace_seconds-help"
                    class="mt-2 text-sm"
                    :class="
                        form.errors.grace_seconds
                            ? 'text-red-700 dark:text-red-400'
                            : 'text-zinc-600 dark:text-zinc-400'
                    "
                >
                    {{
                        form.errors.grace_seconds ??
                        'Extra time before a late ping counts as down, for jobs that take a while to finish.'
                    }}
                </p>
            </div>

            <div v-if="!isHeartbeat">
                <label for="timeout_seconds" class="block text-sm font-medium">Timeout</label>
                <div class="relative mt-2 w-40">
                    <input
                        id="timeout_seconds"
                        v-model.number="form.timeout_seconds"
                        type="number"
                        min="1"
                        max="60"
                        :aria-invalid="form.errors.timeout_seconds ? 'true' : undefined"
                        aria-describedby="timeout_seconds-help"
                        class="field mt-0 pr-18 tabular-nums"
                        :class="{ 'field-invalid': form.errors.timeout_seconds }"
                    />
                    <span
                        class="pointer-events-none absolute inset-y-0 right-3 flex items-center text-sm text-zinc-500"
                        aria-hidden="true"
                    >
                        seconds
                    </span>
                </div>
                <p
                    id="timeout_seconds-help"
                    class="mt-2 text-sm"
                    :class="
                        form.errors.timeout_seconds
                            ? 'text-red-700 dark:text-red-400'
                            : 'text-zinc-600 dark:text-zinc-400'
                    "
                >
                    {{ form.errors.timeout_seconds ?? 'Must not be longer than the check interval.' }}
                </p>
            </div>

            <div v-if="!isHeartbeat">
                <label for="down_confirmations" class="block text-sm font-medium">Confirm down after</label>
                <select
                    id="down_confirmations"
                    v-model.number="form.down_confirmations"
                    :aria-invalid="form.errors.down_confirmations ? 'true' : undefined"
                    aria-describedby="down_confirmations-help"
                    class="field w-48"
                    :class="{ 'field-invalid': form.errors.down_confirmations }"
                >
                    <option v-for="count in confirmationOptions" :key="count" :value="count">
                        {{ count }} failed check{{ count > 1 ? 's' : '' }}
                    </option>
                </select>
                <p
                    id="down_confirmations-help"
                    class="mt-2 text-sm"
                    :class="
                        form.errors.down_confirmations
                            ? 'text-red-700 dark:text-red-400'
                            : 'text-zinc-600 dark:text-zinc-400'
                    "
                >
                    {{
                        form.errors.down_confirmations ??
                        'Failed checks in a row before the monitor counts as down. Rechecks run 30 seconds apart.'
                    }}
                </p>
            </div>
        </fieldset>

        <fieldset v-if="isHttp" class="space-y-5 border-t border-zinc-200 p-6 dark:border-zinc-800">
            <legend class="sr-only">Response</legend>
            <h2 class="text-sm font-semibold" aria-hidden="true">Response</h2>

            <div>
                <span id="status_codes-label" class="block text-sm font-medium">Accepted status codes</span>
                <div class="mt-2 flex items-center gap-3" role="group" aria-labelledby="status_codes-label">
                    <input
                        id="status_code_min"
                        v-model.number="form.status_code_min"
                        type="number"
                        min="100"
                        max="599"
                        aria-label="Minimum status code"
                        :aria-invalid="form.errors.status_code_min ? 'true' : undefined"
                        aria-describedby="status_codes-help"
                        class="field mt-0 w-24 font-mono"
                        :class="{ 'field-invalid': form.errors.status_code_min }"
                    />
                    <span class="text-sm text-zinc-600 dark:text-zinc-400">to</span>
                    <input
                        id="status_code_max"
                        v-model.number="form.status_code_max"
                        type="number"
                        min="100"
                        max="599"
                        aria-label="Maximum status code"
                        :aria-invalid="form.errors.status_code_max ? 'true' : undefined"
                        aria-describedby="status_codes-help"
                        class="field mt-0 w-24 font-mono"
                        :class="{ 'field-invalid': form.errors.status_code_max }"
                    />
                </div>
                <div id="status_codes-help" class="mt-2 space-y-1 text-sm">
                    <template v-if="form.errors.status_code_min || form.errors.status_code_max">
                        <p v-if="form.errors.status_code_min" class="text-red-700 dark:text-red-400">
                            {{ form.errors.status_code_min }}
                        </p>
                        <p v-if="form.errors.status_code_max" class="text-red-700 dark:text-red-400">
                            {{ form.errors.status_code_max }}
                        </p>
                    </template>
                    <p v-else class="text-zinc-600 dark:text-zinc-400">A response outside this range counts as down.</p>
                </div>
            </div>

            <div>
                <label class="flex w-fit cursor-pointer items-center gap-2.5 text-sm font-medium">
                    <input
                        v-model="form.follow_redirects"
                        type="checkbox"
                        aria-describedby="follow_redirects-help"
                        class="size-4 rounded border-zinc-300 accent-emerald-600 dark:accent-emerald-500"
                    />
                    Follow redirects
                </label>
                <p id="follow_redirects-help" class="mt-1.5 ml-6.5 text-sm text-zinc-600 dark:text-zinc-400">
                    When off, a 3xx response is checked against the range above.
                </p>
            </div>

            <div>
                <label class="flex w-fit cursor-pointer items-center gap-2.5 text-sm font-medium">
                    <input
                        v-model="form.check_ssl"
                        type="checkbox"
                        aria-describedby="check_ssl-help"
                        class="size-4 rounded border-zinc-300 accent-emerald-600 dark:accent-emerald-500"
                    />
                    Check SSL certificate expiry
                </label>
                <p id="check_ssl-help" class="mt-1.5 ml-6.5 text-sm text-zinc-600 dark:text-zinc-400">
                    Once a day, for HTTPS URLs.
                </p>
            </div>

            <div>
                <label class="flex w-fit cursor-pointer items-center gap-2.5 text-sm font-medium">
                    <input
                        v-model="form.check_domain"
                        type="checkbox"
                        aria-describedby="check_domain-help"
                        class="size-4 rounded border-zinc-300 accent-emerald-600 dark:accent-emerald-500"
                    />
                    Check domain expiry
                </label>
                <p id="check_domain-help" class="mt-1.5 ml-6.5 text-sm text-zinc-600 dark:text-zinc-400">
                    Once a day, from the registry. Some registries, like .de, do not publish it.
                </p>
            </div>
        </fieldset>

        <fieldset v-if="isHttp" class="space-y-5 border-t border-zinc-200 p-6 dark:border-zinc-800">
            <legend class="sr-only">Content checks</legend>
            <h2 class="text-sm font-semibold" aria-hidden="true">Content checks</h2>

            <div>
                <label for="required_keyword" class="block text-sm font-medium">Required keyword</label>
                <input
                    id="required_keyword"
                    v-model="form.required_keyword"
                    type="text"
                    placeholder="Add to cart"
                    autocomplete="off"
                    :aria-invalid="form.errors.required_keyword ? 'true' : undefined"
                    aria-describedby="required_keyword-help"
                    class="field"
                    :class="{ 'field-invalid': form.errors.required_keyword }"
                />
                <p
                    id="required_keyword-help"
                    class="mt-2 text-sm"
                    :class="
                        form.errors.required_keyword
                            ? 'text-red-700 dark:text-red-400'
                            : 'text-zinc-600 dark:text-zinc-400'
                    "
                >
                    {{
                        form.errors.required_keyword ??
                        'Down if this text is missing from the page source (view-source:), which may differ from what the browser shows. Case does not matter.'
                    }}
                </p>
            </div>

            <div>
                <label for="forbidden_keyword" class="block text-sm font-medium">Forbidden keyword</label>
                <input
                    id="forbidden_keyword"
                    v-model="form.forbidden_keyword"
                    type="text"
                    placeholder="Fatal error"
                    autocomplete="off"
                    :aria-invalid="form.errors.forbidden_keyword ? 'true' : undefined"
                    aria-describedby="forbidden_keyword-help"
                    class="field"
                    :class="{ 'field-invalid': form.errors.forbidden_keyword }"
                />
                <p
                    id="forbidden_keyword-help"
                    class="mt-2 text-sm"
                    :class="
                        form.errors.forbidden_keyword
                            ? 'text-red-700 dark:text-red-400'
                            : 'text-zinc-600 dark:text-zinc-400'
                    "
                >
                    {{ form.errors.forbidden_keyword ?? 'Down if this text appears, like an error message.' }}
                </p>
            </div>

            <div>
                <label for="min_body_bytes" class="block text-sm font-medium">Minimum body size</label>
                <div class="relative mt-2 w-40">
                    <input
                        id="min_body_bytes"
                        v-model.number="form.min_body_bytes"
                        type="number"
                        min="1"
                        placeholder="500"
                        :aria-invalid="form.errors.min_body_bytes ? 'true' : undefined"
                        aria-describedby="min_body_bytes-help"
                        class="field mt-0 pr-14 tabular-nums"
                        :class="{ 'field-invalid': form.errors.min_body_bytes }"
                    />
                    <span
                        class="pointer-events-none absolute inset-y-0 right-3 flex items-center text-sm text-zinc-500"
                        aria-hidden="true"
                    >
                        bytes
                    </span>
                </div>
                <p
                    id="min_body_bytes-help"
                    class="mt-2 text-sm"
                    :class="
                        form.errors.min_body_bytes
                            ? 'text-red-700 dark:text-red-400'
                            : 'text-zinc-600 dark:text-zinc-400'
                    "
                >
                    {{ form.errors.min_body_bytes ?? 'Down if the page is smaller, like a blank page.' }}
                </p>
            </div>
        </fieldset>

        <fieldset class="space-y-3 border-t border-zinc-200 p-6 dark:border-zinc-800">
            <legend class="sr-only">Alerts</legend>
            <h2 class="text-sm font-semibold" aria-hidden="true">Alerts</h2>

            <template v-if="contacts.length > 0">
                <p class="text-sm text-zinc-600 dark:text-zinc-400">
                    Who hears about it when this monitor goes down and when it recovers.
                </p>
                <ul class="space-y-2.5">
                    <li v-for="contact in contacts" :key="contact.id">
                        <label class="flex w-fit cursor-pointer items-start gap-2.5 text-sm">
                            <input
                                v-model="form.alert_contact_ids"
                                type="checkbox"
                                :value="contact.id"
                                class="mt-0.5 size-4 rounded border-zinc-300 accent-emerald-600 dark:accent-emerald-500"
                            />
                            <span class="min-w-0">
                                <span class="font-medium">{{ contact.name }}</span>
                                <span v-if="!contact.enabled" class="text-zinc-500"> (disabled)</span>
                                <span
                                    class="block truncate font-mono text-[0.8125rem] text-zinc-600 dark:text-zinc-400"
                                >
                                    {{ contact.target }}
                                </span>
                            </span>
                        </label>
                    </li>
                </ul>
                <p v-if="contactsError" class="text-sm text-red-700 dark:text-red-400">{{ contactsError }}</p>
            </template>

            <p v-else class="text-sm text-zinc-600 dark:text-zinc-400">
                No alert contacts yet.
                <Link
                    href="/alert-contacts/create"
                    class="font-medium text-zinc-900 underline-offset-2 hover:underline dark:text-zinc-100"
                    >Add one</Link
                >
                to hear about downtime.
            </p>
        </fieldset>

        <fieldset class="space-y-5 border-t border-zinc-200 p-6 dark:border-zinc-800">
            <legend class="sr-only">Agent</legend>
            <div>
                <h2 class="text-sm font-semibold" aria-hidden="true">Agent</h2>
                <p class="mt-1 text-sm text-zinc-600 dark:text-zinc-400">
                    Sent with each down and up alert to webhook contacts, so an agent knows where to look.
                </p>
            </div>

            <div>
                <label for="repository" class="block text-sm font-medium">
                    Repository <span class="font-normal text-zinc-500">(optional)</span>
                </label>
                <input
                    id="repository"
                    v-model="form.repository"
                    type="text"
                    placeholder="owner/name"
                    autocomplete="off"
                    spellcheck="false"
                    :aria-invalid="form.errors.repository ? 'true' : undefined"
                    aria-describedby="repository-help"
                    class="field font-mono"
                    :class="{ 'field-invalid': form.errors.repository }"
                />
                <p
                    id="repository-help"
                    class="mt-2 text-sm"
                    :class="
                        form.errors.repository ? 'text-red-700 dark:text-red-400' : 'text-zinc-600 dark:text-zinc-400'
                    "
                >
                    {{ form.errors.repository ?? 'The code behind this site, as owner/name. Not a full URL.' }}
                </p>
            </div>

            <div>
                <label for="agent_notes" class="block text-sm font-medium">
                    Notes for the agent <span class="font-normal text-zinc-500">(optional)</span>
                </label>
                <textarea
                    id="agent_notes"
                    v-model="form.agent_notes"
                    rows="4"
                    placeholder="Deployed with Forge. Errors go to the Sentry project shop. The queue worker often stalls."
                    :aria-invalid="form.errors.agent_notes ? 'true' : undefined"
                    aria-describedby="agent_notes-help"
                    class="field h-auto resize-y py-2 leading-6"
                    :class="{ 'field-invalid': form.errors.agent_notes }"
                />
                <p
                    id="agent_notes-help"
                    class="mt-2 text-sm"
                    :class="
                        form.errors.agent_notes ? 'text-red-700 dark:text-red-400' : 'text-zinc-600 dark:text-zinc-400'
                    "
                >
                    {{
                        form.errors.agent_notes ??
                        'Where it runs, where the logs are, what to check first. Never put secrets here.'
                    }}
                </p>
            </div>
        </fieldset>

        <div class="flex justify-end gap-3 border-t border-zinc-200 px-6 py-4 dark:border-zinc-800">
            <Link href="/monitors" class="btn btn-secondary">Cancel</Link>
            <button type="submit" class="btn btn-primary" :disabled="form.processing">
                <template v-if="monitor">{{ form.processing ? 'Saving…' : 'Save changes' }}</template>
                <template v-else>{{ form.processing ? 'Creating…' : 'Create monitor' }}</template>
            </button>
        </div>
    </form>
</template>
