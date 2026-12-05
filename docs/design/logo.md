# Logo

## Mark

An open ring around a filled dot, on a 20 x 20 grid.

- **Ring with a gap:** one check cycle. The gap, at about one o'clock, is the interval still running until the next check. It turns the old closed ring into a mark that says "monitoring", not just "target".
- **Dot:** the monitored site, alive.
- One colour, full opacity. The old mark drew the ring at 35 % opacity, which faded out at 16 to 20 px; the gap now carries the hierarchy instead.

Geometry: ring radius 7.25, stroke 2 (2.25 in the favicon), round caps, arc of 310° from -35° clockwise to -85°; dot radius 3 (3.25 in the favicon). At 20 px the stroke lands on 2 device pixels and the gap stays about 4 px wide.

## Colour

| Context | Light | Dark |
|---|---|---|
| UI (via `currentColor`) | `text-emerald-600` | `dark:text-emerald-400` |
| Favicon | `#059669` (emerald-600) | `#34d399` (emerald-400), via `prefers-color-scheme` inside the SVG |

The wordmark `monitor-uptime` stays plain text next to the mark: `text-sm font-semibold tracking-tight`, lowercase, gap `2.5` (10 px) at 20 px.

## Sizes

- 20 px (`size-5`): top bar and login.
- 32 px (`size-8`): empty state.
- 16 px: favicon. Do not go below.

## Component source: `resources/js/components/AppLogo.vue`

Not written by the design session (application code). Copy as is:

```vue
<script setup lang="ts">
// Logo mark only. Size and colour come from the parent's classes,
// e.g. <AppLogo class="size-5 text-emerald-600 dark:text-emerald-400" />.
</script>

<template>
    <svg viewBox="0 0 20 20" fill="none" aria-hidden="true">
        <path d="M15.94 5.84A7.25 7.25 0 1 1 10.63 2.78" stroke="currentColor" stroke-width="2" stroke-linecap="round" />
        <circle cx="10" cy="10" r="3" fill="currentColor" />
    </svg>
</template>
```

No `width`/`height` on the `<svg>`: the parent's `size-*` class sets both.

## Favicon

`public/favicon.svg` holds the mark. To wire it, in `resources/views/app.html`, inside `<head>`:

```html
<link rel="icon" href="/favicon.svg" type="image/svg+xml">
```

`public/favicon.ico` is still the starter's icon. Browsers that ignore SVG favicons (and direct requests to `/favicon.ico`) will show it: delete it, or regenerate it from `favicon.svg` (16, 32, 48 px).
