# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

One administrator (the owner) who monitors their own sites and their clients' sites. Uses the app mostly on a desktop browser, a few dozen monitors (10 to 50). Single account created with the `user:create` console command; no registration, no other roles.

## Product Purpose

Self-hosted uptime monitoring: check HTTP endpoints on an interval, record history and latency, open incidents when a site is down, compute uptime over selectable periods. Success means the owner trusts the status shown: no false "down" and no missed outage.

## Positioning

A self-hosted UptimeRobot equivalent with every feature unlocked, paid tiers included, and no limits on monitors, intervals or history. Feature parity with UptimeRobot is the target, with one exception for now: no SMS alerts (possibly later through a webhook to n8n and WhatsApp). No upsell, lock or quota ever appears in the UI. False-positive guards (required and forbidden keywords, minimum body size, confirmation retries) are a core promise, not an extra.

## Operating Context

The owner adds a monitor when a site goes live, adjusts it rarely, and mostly reads the list and dashboard to confirm everything is up. Alerts (email, ntfy) will bring them back into the app when something fails.

## Capabilities and Constraints

- Monitor fields: name, URL, interval (30 s to 24 h), timeout (1 to 60 s, not above the interval), accepted status code range (100 to 599, default 200 to 299), follow redirects. Keyword guards, minimum body size, confirmation count and pause exist in the schema and arrive in later steps.
- Stack: Laravel Rust backend, Vue 3 + Inertia v3 + TypeScript + Tailwind v4, PostgreSQL. Server-side validation; errors reach the page through Inertia `useForm`.
- Parity features to plan beyond the current roadmap (UptimeRobot paid tiers): more monitor types (keyword, ping, port, heartbeat/cron, DNS), 30-second checks, maintenance windows, monitor groups, search/filter/sort ("down first"), bulk actions, test notification, more alert channels (Slack, Discord, Telegram, webhook), MTBF, custom-range uptime, long history (365 days and more). Multi-region checks are undecided: one self-hosted server checks from one place.
- Roadmap: MVP (auth, monitors CRUD, HTTP checks, history, incidents, uptime %, dashboard), then alerts, then SSL and domain expiry, then public status pages per client.
- Learning project: the owner writes the application code, so UI patterns should stay standard and implementable without component libraries.

## Brand Commitments

- Name `monitor-uptime`, written in lowercase.
- UI copy in English.
- Incumbent look set by the login page (`resources/js/pages/auth/Login.vue`): zinc neutrals, emerald accent, Instrument Sans, dark mode follows the system.

## Evidence on Hand

No real monitor data, screenshots or check history yet. Do not invent uptime figures or status in designs presented as real.

## Product Principles

1. Trust over decoration: every status shown must be true and explainable.
2. The common path is fast: add a monitor with sensible defaults in under a minute.
3. Standard affordances: tables, forms and buttons behave as the owner already expects.
4. Calm by default, loud only when something is down.
