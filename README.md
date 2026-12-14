# monitor-uptime

A self-hosted uptime monitor. The goal is full feature parity with UptimeRobot, paid tiers included: every feature unlocked, no limits on monitors, intervals or history, and no upsell anywhere in the UI.

![Monitor list with uptime, latest incidents and 24 h bars](docs/screenshot.webp)

## Features

### Monitoring

- HTTP, TCP port, ping, DNS and heartbeat (cron) monitors
- Checks every 30 s to 24 h, with timeout, accepted status codes and redirect handling
- False-positive guards: required keyword, forbidden keyword (both case-insensitive), minimum body size
- Confirmation retries before a monitor is marked down
- Check history with latency, incidents with their cause, checks kept 90 days
- SSL certificate and domain name expiry, checked daily, with reminders
- Maintenance windows that pause checks

### Pages

- Dashboard and monitor list with 24 h bars, uptime, search, status filter, sort, groups and bulk actions
- Monitor page with current status, uptime and MTBF over 24 h, 7 days, 30 days or a custom range, a response time chart and incidents
- One public status page per client
- Light and dark mode, following the system setting

### Alerts

- Email, [ntfy](https://ntfy.sh), Slack, Discord, Telegram and webhook contacts, attached per monitor
- Down, up, expiry and test alerts
- A weekly uptime report every Monday at 07:00 UTC to the enabled email contacts: uptime, incidents and downtime per monitor over 7 days

### Agent integration

- API keys and a read-only REST API
- Per-monitor `repository` and `agent_notes` to guide an investigating agent
- Signed webhook alerts with incident context
- An MCP endpoint exposing monitors and incidents, and creating, editing, pausing and resuming monitors with a key that allows changes

### Account

- Single admin account, created from the command line (no public sign-up)
- Login with rate limiting (5 attempts per minute), "keep me signed in", logout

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

## Production

The production stack is one Docker image, run as four services by `docker-compose.prod.yml`: migrations (once, at start), the web app on port 8090, the queue worker and the scheduler, plus PostgreSQL.

Build the image:

```bash
docker build -t monitor-uptime .
```

Create `.env.production` from the example:

```bash
cp .env.production.example .env.production
```

Generate an application key and paste it into `APP_KEY`:

```bash
docker run --rm monitor-uptime ./monitor-uptime key:generate --show
```

Then set a PostgreSQL password in both `POSTGRES_PASSWORD` and `DATABASE_URL`, and `APP_URL` to the public address. Optional settings:

- Email alerts: `MAIL_MAILER` and its key, plus `MAIL_FROM_ADDRESS` on a domain verified with the provider:
  - `brevo` with `BREVO_API_KEY` (a transactional email key; Brevo disables keys unused for 90 days, which the weekly report prevents)
  - `resend` with `RESEND_API_KEY`
  - `log` writes emails to the logs instead of sending them
- Telegram alerts: `TELEGRAM_BOT_TOKEN`
- Reverse proxy: `TRUSTED_PROXIES`, a comma-separated list of the IP addresses or networks allowed to send `X-Forwarded-*` headers, or `*` for whichever proxy calls the app. It defaults to the private networks (`10.0.0.0/8,172.16.0.0/12,192.168.0.0/16`), which covers a proxy in a Docker network such as Dokploy's Traefik. If your proxy is elsewhere, set it: otherwise redirects fall back to `http://` and the browser blocks the login.

Start the stack:

```bash
docker compose -f docker-compose.prod.yml up -d
```

Create the admin account:

```bash
docker compose -f docker-compose.prod.yml exec app ./monitor-uptime user:create
```

### Prebuilt image

Every push to `main` and `dev` publishes `ghcr.io/anthonymarcelin/monitor-uptime` on GitHub Container Registry, tagged with the branch name, `sha-<commit>` and, for a `v*` tag, the version (`1.0.0`). The package is public, so you can skip the build and pull it.

### Dokploy

`docker-compose.dokploy.yml` runs the published image on [Dokploy](https://dokploy.com):

1. Create a Compose service from this repository's Git URL, with `docker-compose.dokploy.yml` as the compose path.
2. In its environment, set the variables of `.env.production.example` (without `POSTGRES_*`: the database is your own, through `DATABASE_URL`) and `IMAGE_TAG`, for example `main` or `1.0.0`. Keep "Create Environment File" on: the services read that `.env`.
3. Add the domain on the `app` service, port 8000. Dokploy's Traefik handles HTTPS.
4. Deploy, then create the admin account from the `app` container's terminal: `./monitor-uptime user:create`.

To redeploy on every merge into `main`, the release workflow calls Dokploy's API after publishing the image. It needs two repository secrets: `DOKPLOY_API_KEY` (from Dokploy, Settings, Profile, API/CLI) and `DOKPLOY_COMPOSE_ID`. The Dokploy address is set in `.github/workflows/release.yml`.

### Watch the watcher

monitor-uptime cannot alert you about its own outage. Check `GET /up` from another machine, for example a scheduled n8n workflow or a cron job that sends an email after two failures in a row.

## Agent integration

The goal: when a site goes down, an agent outside the app investigates and proposes a fix. monitor-uptime provides the trigger and the context; the agent and its orchestration (n8n, a GitHub Action running Claude Code, Codex...) are yours.

### API

Create a key under **API keys**. Every request sends it as a bearer token:

```bash
curl -H "Authorization: Bearer $MONITOR_UPTIME_KEY" https://uptime.example.com/api/monitors
```

| Endpoint | Returns |
|---|---|
| `GET /api/monitors` | All monitors with their status |
| `GET /api/monitors/{id}` | One monitor with its agent context and open incident |
| `GET /api/incidents?open=true` | Incidents, optionally only open ones |

The API is read-only.

### MCP

`POST /api/mcp` is a [Model Context Protocol](https://modelcontextprotocol.io) server over Streamable HTTP, behind the same bearer token. Its read tools: `list_monitors`, `get_monitor`, `list_incidents`, `list_alert_contacts` and `list_monitor_groups`. A key created with "Allow changes" also gets `create_monitor` (only a name and a target are needed, the rest takes the web form defaults), `update_monitor` (only the fields passed change), `pause_monitor` and `resume_monitor`. Monitors cannot be deleted through MCP.

To connect Claude Code:

```bash
claude mcp add --transport http monitor-uptime https://uptime.example.com/api/mcp --header "Authorization: Bearer mu_..."
```

### Webhook alerts

Attach a webhook alert contact to the monitors the agent should watch. On down and up, it receives a JSON payload with an `agent` object: stable incident id, `repository`, `agent_notes`, the failed check, the latest checks and the API link for the monitor.

Each webhook contact has a signing secret, shown on its edit page. The request carries `X-Monitor-Uptime-Signature: sha256=<hex>`, the HMAC-SHA256 of the raw body with that secret. Verify it before trusting the payload.

## Development

Run the test suite (it needs the PostgreSQL container):

```bash
cargo test --no-fail-fast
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

Design references live in `PRODUCT.md` (product context) and `docs/design/` (page specs and logo). `AGENTS.md` and `.agents/skills/` come from the Laravel for Rust starter: they still describe its React frontend, the app itself uses Vue.

## License

MIT. See [LICENSE.md](LICENSE.md).
