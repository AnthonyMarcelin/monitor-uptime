import type { AlertKind } from '../types/alert-contact';

export type AlertKindInfo = {
    label: string;
    description: string;
    target: {
        label: string;
        type: 'email' | 'url' | 'text';
        placeholder: string;
        help: string;
    };
};

export const alertKinds: Record<AlertKind, AlertKindInfo> = {
    email: {
        label: 'Email',
        description: 'A message to an inbox.',
        target: {
            label: 'Email address',
            type: 'email',
            placeholder: 'you@example.com',
            help: 'Down and recovery alerts go to this address.',
        },
    },
    ntfy: {
        label: 'ntfy',
        description: 'A push notification to a phone or desktop.',
        target: {
            label: 'Topic URL',
            type: 'url',
            placeholder: 'https://ntfy.sh/my-topic',
            help: 'The ntfy server followed by the topic. Subscribe to the same topic in the ntfy app.',
        },
    },
    slack: {
        label: 'Slack',
        description: 'A message in a Slack channel.',
        target: {
            label: 'Webhook URL',
            type: 'url',
            placeholder: 'https://hooks.slack.com/services/…',
            help: 'Create an incoming webhook for the channel in your Slack app settings, then paste its URL.',
        },
    },
    discord: {
        label: 'Discord',
        description: 'A message in a Discord channel.',
        target: {
            label: 'Webhook URL',
            type: 'url',
            placeholder: 'https://discord.com/api/webhooks/…',
            help: 'In the channel settings, open Integrations, then Webhooks, create one and copy its URL.',
        },
    },
    telegram: {
        label: 'Telegram',
        description: 'A message from your bot to a chat.',
        target: {
            label: 'Chat ID',
            type: 'text',
            placeholder: '-1001234567890 or @my_channel',
            help: 'Add your bot to the group or channel, then enter its chat ID or its public @name.',
        },
    },
    webhook: {
        label: 'Webhook',
        description: 'A JSON POST to any URL, like n8n.',
        target: {
            label: 'URL',
            type: 'url',
            placeholder: 'https://n8n.example.com/webhook/uptime',
            help: 'Receives a JSON body with the event, the message, the monitor and its details.',
        },
    },
};
