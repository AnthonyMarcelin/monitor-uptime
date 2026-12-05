# Monitors CRUD: design spec

Mode: Operate. Surface inside the world set by `resources/js/pages/auth/Login.vue`. No new visual identity: same tokens, same field style, same button.

## Decisions

| Topic | Decision | Why |
|---|---|---|
| Form location | Dedicated pages `monitors/Create` and `monitors/Edit`, one shared `MonitorForm` component | Shareable URL, no open/close state to manage, needs two small `create` and `edit` handlers on the Rust side |
| List shape | Table, one row per monitor, sorted by name (server order) | 10 to 50 rows, scanned column by column |
| Status column | Present from day one, every row shows "Not checked yet" | Keeps the layout stable when checks land |
| Delete confirmation | Inline in the row, no modal | Modals are a last resort in app UI; the confirm stays next to the name it concerns |
| Interval input | `<select>` of presets, value in seconds | Nobody types 86400; presets cover real use |
| Filter | Not built. Reserved slot in the toolbar above the table | Later step |
| Success feedback | None in MVP (redirect to the list, new row visible in sorted order) | Backend sends no flash yet. Open question below |

## Shared tokens (from Login.vue)

- Page: `bg-zinc-100 text-zinc-900`, dark `bg-zinc-950 text-zinc-100`, `dark:scheme-dark`, emerald selection.
- Surface (card, table): `bg-white border border-zinc-200 rounded-lg`, dark `bg-zinc-900 border-zinc-800`.
- Secondary text: `text-zinc-600` / dark `text-zinc-400`. Mono for URLs and codes: `font-mono text-[0.8125rem]`.
- Primary button: the login button, auto width (`h-9 px-3.5` in the app, `h-10` stays for login).
- Secondary button: `border border-zinc-300 bg-white text-zinc-800 hover:bg-zinc-50`, dark `border-zinc-700 bg-zinc-900 text-zinc-200 hover:bg-zinc-800`.
- Danger: text `text-red-700` / dark `text-red-400`; solid danger button `bg-red-600 text-white hover:bg-red-700` only inside the delete confirmation.
- Fields: the `.field` and `.field-invalid` classes. They are now needed on three pages: move them to `resources/css/app.css` (`@layer components`) instead of copying the scoped style.
- Status dots (8 px circle + text label, never colour alone): unknown `bg-zinc-400`, up `bg-emerald-500`, down `bg-red-600`, paused `bg-amber-500`. Only "unknown" is used in this step.
- Focus: `focus-visible:outline-2 outline-offset-2 outline-emerald-600` on every interactive element.

## App shell (new, shared by Index, Create, Edit)

A layout component wrapping authenticated pages.

- Top bar, `h-14`, `border-b border-zinc-200` / dark `zinc-800`, background same as page.
- Left: `<AppLogo class="size-5 text-emerald-600 dark:text-emerald-400" />` + `monitor-uptime` (see `docs/design/logo.md`), links to `/monitors`. Next to it a nav with one link "Monitors", active state `text-zinc-900 font-medium` vs `text-zinc-600`.
- Right: "Log out" as `<Link href="/logout" method="post" as="button">`, secondary text style.
- Content: `mx-auto max-w-5xl px-6 py-8`.
- Uses Inertia persistent layout so the bar does not re-render between pages.

## Page 1: `monitors/Index`

Prop: `monitors: Monitor[]` (already sorted by name).

### Layout

1. Page header, one row: `h1` "Monitors" (`text-2xl font-semibold tracking-tight`) with the count beside it in secondary text ("12"), primary button "Add monitor" aligned right, links to `/monitors/create`.
2. Toolbar slot (empty for now, keep the gap so the filter fits later).
3. Table card.

### Table columns

| Column | Content | Notes |
|---|---|---|
| Status | dot + "Not checked yet" | `text-sm text-zinc-600`, fixed width |
| Monitor | name on line 1 (`font-medium`), URL on line 2 (mono, secondary, truncated with `title` attribute holding the full URL) | widest column |
| Interval | "Every 5 min" | humanised from `interval_seconds`: < 60 → "30 s", < 3600 → "N min", else "N h" |
| Expected | `200 to 299` in mono | `status_code_min` to `status_code_max` |
| Actions | "Edit" link, "Delete" button, both text-style | right aligned |

- Header row: `text-xs font-medium uppercase tracking-wide text-zinc-500`, `bg-zinc-50` / dark `bg-zinc-900/60`.
- Rows: `border-t`, `hover:bg-zinc-50` / dark `hover:bg-zinc-800/50`, comfortable height (`py-3`).
- Below `sm` (640 px): hide Interval and Expected; Status shrinks to the dot with an `sr-only` label.

### Delete flow (inline)

State: one `confirmingId: number | null` in the page.

1. Click "Delete" on a row: that row's Actions cell swaps to: text "Delete this monitor?" + secondary "Cancel" + danger solid "Delete". Focus moves to "Cancel" (safe default).
2. "Cancel" or `Escape` restores the row, focus goes back to its "Delete" button.
3. Confirm: `router.delete('/monitors/{id}', { preserveScroll: true })`. While the request runs the danger button reads "Deleting…" and is disabled.
4. Opening another row's confirmation closes the first.
5. The row's name stays visible during confirmation, so the user knows what they delete.

### Empty state

Replaces the table card content (card stays, header stays without the count).

- `<AppLogo class="size-8 text-emerald-600 dark:text-emerald-400" />`.
- Title: "No monitors yet"
- Text: "Add a URL and monitor-uptime will check it on the interval you choose."
- Primary button: "Add your first monitor".
- Centered, `py-16`.

## Page 2 and 3: `monitors/Create`, `monitors/Edit`

Same `MonitorForm` component. Props for Edit: `monitor: Monitor`. Create gets no prop and uses the defaults.

### Header

- Back link above the title: "← Monitors" (secondary, links to `/monitors`).
- `h1`: "Add monitor" / "Edit monitor". On Edit, the monitor name under it in secondary text.

### Form

Single column, `max-w-xl`, inside a card (`p-6`). Three groups separated by a divider, each with a small heading (`text-sm font-semibold`):

**Target**
- `name`: label "Name", placeholder "Client website", `autofocus` on Create.
- `url`: label "URL", `type="url"`, placeholder `https://example.com`, `autocomplete="off"`, mono input text.

**Check**
- `interval_seconds`: label "Check every", `<select>` with: 30 seconds, 1 minute, 5 minutes, 10 minutes, 15 minutes, 30 minutes, 1 hour, 6 hours, 12 hours, 24 hours. Default 5 minutes (300). On Edit, if the stored value is not a preset, add it as an extra option so nothing is lost.
- `timeout_seconds`: label "Timeout", `type="number"` min 1 max 60, a "seconds" suffix inside the field (right side, secondary). Default 30. Help text: "Must not be longer than the check interval."

**Response**
- Status codes: label "Accepted status codes" over two number inputs on one row (`status_code_min`, `status_code_max`, min 100 max 599, width ~6rem each) with the word "to" between them. Default 200 and 299. Help text: "A response outside this range counts as down." Each input gets its own error line; show the two errors stacked under the row.
- `follow_redirects`: checkbox, label "Follow redirects", help text below in secondary: "When off, a 3xx response is checked against the range above." Default on (database default).

### Errors and states

- Server errors: `form.errors.<field>` under each field, same markup as login (`aria-invalid`, `aria-describedby`, red text, `.field-invalid`).
- Help text and error share the slot under the field: the error replaces the help text while present.
- No client-side validation beyond native `min`/`max`/`type`; the server is the source of truth. Use `novalidate` on the form like login so server messages are the ones shown.
- Submitting: primary button reads "Creating…" / "Saving…", disabled with `cursor-wait`.
- Edit: `form.put('/monitors/{id}')`. Create: `form.post('/monitors')`.

### Actions

Footer of the card, right aligned: "Cancel" (secondary, links to `/monitors`) then primary "Create monitor" / "Save changes". Enter submits.

## Copy summary

| Key | Text |
|---|---|
| Index title | Monitors |
| Add button | Add monitor |
| Status unknown | Not checked yet |
| Interval cell | Every 5 min |
| Delete confirm | Delete this monitor? / Cancel / Delete / Deleting… |
| Empty title | No monitors yet |
| Empty text | Add a URL and monitor-uptime will check it on the interval you choose. |
| Empty button | Add your first monitor |
| Form titles | Add monitor / Edit monitor |
| Submit | Create monitor / Save changes (Creating… / Saving…) |
| Timeout help | Must not be longer than the check interval. |
| Codes help | A response outside this range counts as down. |
| Redirects help | When off, a 3xx response is checked against the range above. |

## Out of scope for this step

Filter, pagination, pause toggle, keyword guards, minimum body size, confirmation count, real status, bulk actions, a delete button on the Edit page.

## Rest of the MVP: Index with checks, and `monitors/Show`

Part of the MVP, built after the CRUD. Target: UptimeRobot feature parity, paid tiers included, never an "Unlock" or quota in the UI. Each item lands with the backend step that produces its data (checks, history, incidents, uptime %). Same world as today (zinc, emerald, system dark mode), not UptimeRobot's look.

### Index, once checks exist (MVP: checks, history, incidents)

The table keeps its shape; columns change:

| Column | Content |
|---|---|
| Status | dot + "Up 2 d 4 h" / "Down 12 min" / "Paused" / "Not checked yet" |
| Monitor | name (link to `monitors/Show`) + URL, plus a small type tag (`HTTP`, later `Ping`, `Port`...) |
| Interval | "Every 5 min" |
| Last 24 h | bar of the latest checks or hourly buckets: one thin segment each, emerald up, red down, zinc no data; uptime % under it, tabular figures |
| Actions | "Edit" and "Delete" as today; a `⋯` menu only once there are more than three actions (Pause, Test notification) |

- Down monitors are the only loud element: red dot, red duration, and the row floats to the top under the "Down first" sort.
- Summary strip above the table: "3 up · 1 down · 0 paused", plain text with dots, not a card per number.
- Toolbar slot fills up: search by name or URL, status filter, sort (Down first, Name, Uptime), later group toggle and bulk select (checkbox column, bulk Pause / Delete).
- Each bar segment gets a tooltip: time range, status, latency.

### `monitors/Show` (MVP: history, incidents, uptime %)

Reached from the monitor name. Top to bottom:

1. **Header:** back link "← Monitors", status dot + name, URL as an external link, type and interval in secondary text. Actions right: Edit, Pause/Resume, Delete; later Test notification.
2. **Now:** one row of three facts, plain text with dividers: Current status ("Up for 2 d 11 h"), Last check ("28 s ago", "Checked every 5 min"), Last 24 h (bar + %, "0 incidents, 0 min down").
3. **Uptime over periods:** 7 days, 30 days, 365 days, custom range (date picker), each with % and "N incidents, X min down"; MTBF beside them.
4. **Response time:** line chart of latency with a period select (last hour, 24 h, 7 d, 30 d), then average, minimum, maximum. Down periods shaded red on the chart.
5. **Incidents:** table of down periods: started, duration, cause (status code, timeout, keyword missing, body too small), resolved or ongoing. Ongoing incident pinned on top in red.
6. **Side column (phase 3 onwards):** SSL certificate expiry, domain expiry, next maintenance window. Each shows the date and days left; amber under 14 days, red under 3.

Below `lg` the side column drops under the main content.

### Other surfaces this implies (later phases)

Incidents (all monitors), maintenance windows, status pages, alert contacts (email, ntfy, then Slack, Discord, Telegram, webhook; SMS left out for now, possibly via webhook to n8n and WhatsApp). Each gets its own spec when its phase starts. The shell's top bar gains one nav link per surface; switch to a sidebar only past five links.

## Open questions

1. Flash message after create, update, delete ("Monitor created")? Needs a flash prop from the backend; easy to add later in the shell.
2. Should a row click open Edit? Kept as explicit "Edit" links for now (keyboard and screen reader friendly, no accidental navigation). Once `Show` exists, the name links to it.
3. Multi-region checks: UptimeRobot checks from several regions. A single self-hosted server checks from one place; remote probes would be a separate project. Undecided.
