# monitor-uptime

A self-hosted uptime monitor. The goal is full feature parity with UptimeRobot, paid tiers included: every feature unlocked, no limits on monitors, intervals or history, and no upsell anywhere in the UI.

> **Status:** early development. Monitors can be created, listed, edited and deleted, but nothing checks them yet. HTTP checks come next.

## Features

### Available

- Single admin account, created from the command line (no public sign-up)
- Login with rate limiting (5 attempts per minute), "keep me signed in", logout
- Monitors: name, URL, check interval (30 s to 24 h), timeout, accepted status code range, follow redirects
- Monitor list with an empty state and inline delete confirmation
- Light and dark mode, following the system setting

### Roadmap

1. **MVP:** HTTP checks with false-positive guards (required keyword, forbidden keyword, minimum body size), confirmation retries before marking a monitor down, check history with latency, incidents with their cause, uptime over selectable periods, dashboard, monitor detail page with a latency chart
2. **Alerts:** email and [ntfy](https://ntfy.sh) when a monitor goes down or comes back up
3. **Expirations:** SSL certificate and domain name
4. **Status pages:** one public page per client
5. **UptimeRobot parity:** more monitor types (keyword, ping, port, heartbeat, DNS), maintenance windows, monitor groups, bulk actions, more alert channels (Slack, Discord, Telegram, webhook), long history

SMS alerts are out of scope for now.

## Stack

- Backend: [Laravel for Rust](https://laravel.com/rust/docs) 0.2 (beta)
- Frontend: Vue 3, [Inertia](https://inertiajs.com) v3, TypeScript, Tailwind CSS v4, Vite Plus
- Database: PostgreSQL

## Requirements

- Rust 1.99 or newer
- Node.js and npm
- Docker (for PostgreSQL in development)
- Optional: the `laravel` CLI. Without it, replace `laravel <command>` with `cargo run -- <command>`

## Getting started

Start PostgreSQL:

```bash
docker compose up -d
```

Install the frontend dependencies:

```bash
npm install
```

Create your `.env` from the example (its database URL already matches `docker-compose.yml`):

```bash
cp .env.example .env
```

Generate the application key:

```bash
laravel key:generate
```

Run the migrations:

```bash
laravel migrate
```

Create the admin account (run it again later to reset the password):

```bash
laravel user:create
```

Start the app (Rust server, queue worker and Vite, with reload on change):

```bash
npm run dev
```

Then open http://localhost:8000 and log in.

## Development

Run the test suite (it needs the PostgreSQL container):

```bash
cargo test
```

Check formatting and lints before committing:

```bash
cargo fmt --check
```

```bash
cargo clippy --all-targets
```

```bash
npm run types:check
```

```bash
npm run check
```

Design references live in `PRODUCT.md` (product context) and `docs/design/` (page specs and logo).

## License

MIT. See [LICENSE.md](LICENSE.md).
