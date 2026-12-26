# Booki visual identity and design system

This is the reference for how Booki looks, moves and speaks, as it will ship in **2.1**. New work extends it, it does not redesign it. When this page and the code disagree, the code in `app/src/bar/` wins and this page should be corrected.

## 1. Character

Booki is a calm, warm Windows dock. It should feel like part of Windows 11, with one personality detail: the capybara and its tan.

- **Calm.** Quiet surfaces, one accent, few borders, no decoration that does not help.
- **Light.** Booki is Rust: it follows the PC by itself, wakes up when Windows says something changed and leaves the rest of the time to you. It is drawn by Rust too, with no web page inside; only quote sizes and memory that were measured.
- **Itself.** One letter, Inter; one material, ink, with glass, solid or none for who prefers them; Windows accent colours when the user asks for them.
- **Warm.** Tan accent, warm neutrals in Settings, rounded shapes, a capybara mascot.
- **One object.** The dock, the notch and their flyouts share one material and one motion language. They read as the same thing in different shapes.

## 2. The capybara and her pond

She is drawn once, in `data/marks.js`, and `node scripts/brand.mjs` makes everything that carries her: icons, tray, installer, logo and PNGs. `npm run bar:assets` hands her to the program. Never edit a copy.

| Shape | Where |
|---|---|
| **Tile** (`marks/tile.svg`) | The icon of the program, the installer and the shortcuts. Up to 40 px it carries the small shape |
| **Dock** (`marks/dock.svg`) | The logo, beside the word: she looks over the bar |
| **Side** (`isotype.svg`, `marks/side.svg`) | The mascot, in the pond and in pictures |
| **Front** (`marks/front.svg`) | When Booki speaks: Settings, notices of its own, tips |
| **Small** (`marks/small.svg`) | By the clock and wherever there are 24 px or fewer |
| **Asleep** (`marks/asleep.svg`) | Where there is nothing: an empty folder or group, nothing copied, nothing found. Never for an error |

- **Whole** she is `data/rig.js`: body, arms, legs, brows, eyelids, mouth and ears apart, ten poses and what she does with them (waves, points, puts on sunglasses, dances, thinks, bathes). She is friendly and a bit of a joker, never in a hurry and never mocking. She points at a tip and gives a thumb up when all is done; she does not appear in an error.
- `logo.svg` on light, `logowhite.svg` on dark; `logoonlytextblack.svg` and `logoonlytextwhite.svg` are the word alone.
- Four colours: tan `#dfaa75`, brown `#b9875f`, ink `#302f35` and pond green `#2f5548` for the tile. Booki Dev has a blue tile.
- Do not redraw, outline, tilt or shade the marks, and do not turn them round: to move her there is the rig. Leave clear space of one ear.
- **The pond** is her place: flat bands of water, a sun or a moon, reeds and oranges, by day in the light theme and by night in the dark one. It is on the welcome, in About, in the installer and under every picture of the README. Flat colour only: no gradients, glows or glass drawn by hand.

### On things

| | |
|---|---|
| ![Poster](mockups/poster.jpg) | ![Pin](mockups/pin.jpg) |
| ![Mug](mockups/mug.jpg) | ![Stickers](mockups/stickers.jpg) |

Mockups made with AI from the drawings above, to see her on paper, metal, clay and vinyl. They open the README. Never use one to show the program: its interface is always photographed on a real Windows.

## 3. Colour

### Brand accent

| Token | Value | Notes |
|---|---|---|
| Booki tan | `#dfaa75` | Booki's own colour, default accent (`config.rs` `default_accent`) |
| Accent | user choice, defaults to tan | `app/src/bar/skin.rs` |
| Mark | derived | The accent for thin things (dots, lines, small icons): the nearest shade with 3:1 on the theme's surface |
| On the accent | derived | Ink on top of the accent, whichever of white or `#241a10` reads better |
| `--danger` | `#c42b1c` | Destructive actions, low battery |

The accent marks the one thing that matters on a surface: the selected option, the running timer ring, the playing level meter, the primary button. Never use it for large fills or body text.

### Where the colours come from

Rules live in `app/src/bar/skin.rs` (pure, unit-tested). Dock, notch and Settings all read colours from there. Three choices, each with one job:

| Choice | Config | Values | What it colours |
|---|---|---|---|
| Style | `surfaceStyle` | `taskbar`, `glass`, `solid` | The material (see Materials) |
| Fill | `surfaceColor` | `auto`, `accent`, `wallpaper`, `#rrggbb` | The dock, notch and flyout background. Ignored by `taskbar` |
| Accent | `colorSource` | `custom`, `windows`, `wallpaper` | Indicators, selection, focus. Never the fill |

- `taskbar` takes the Windows 11 taskbar's fill: `#202020` dark, `#eeeeee` light, or a deep accent shade (accent mixed 45% toward black) when Windows shows the accent on the taskbar (dark mode only). With the theme on System it follows the Windows mode, not the app mode.
- Fill `accent` is that neutral with a touch of the accent, dark or light with the theme: the same hue, very little of it (`skin.rs`). Never the accent itself.
- Fill `auto` is the style's neutral: `#2c2c2c` / `#fcfcfc` for Glass, the theme surface for Solid. `wallpaper` mixes the wallpaper colour 72% toward `#202020` (dark) or toward white (light).
- What Windows reports and what the desktop picture looks like (its accent, and how dark and light it is along each edge) is read once in Rust (`look.rs`, `wallpaper.rs`) and announced to every window only when it changes.
- Light, dark and the contrast themes of Windows are all told in `skin.rs`.
- Config rev 11 migrated the old single source: "Like Windows" became the Taskbar style, "Wallpaper" became the wallpaper fill, a picked glass colour became the fill, and Mica became Solid with the wallpaper fill.

### Themes

Settings › Appearance starts with twelve (`app/src/bar/prefs/look.rs`). The first come from the desktop picture: Rust finds the colours it is made of (`colour.rs`, in Oklab, so all of them come out equally light) and they change with it. Then Booki's own, and one to make by eye. A theme is a colour and how much of it the bar takes; it never changes light or dark, the size or the apps.

### Suggested colours for groups

Booki tan leads, followed by Pantone Colors of the Year that sit well beside it (close sRGB matches, not print references):

Booki `#dfaa75` · Mocha Mousse `#a47864` · Peach Fuzz `#ffbe98` · Living Coral `#ff6f61` · Tangerine Tango `#dd4124` · Viva Magenta `#bb2649` · Radiant Orchid `#b163a3` · Very Peri `#6667ab` · Classic Blue `#0f4c81` · Emerald `#009473` · Greenery `#88b04b` · Illuminating `#f5df4d`.

Any other colour stays one click away.

### Picked fills

Any `#rrggbb` saved as a fill by an older version is kept. When it is dark or light enough to fight the theme, `surfaceForeground()` picks the ink (`#1b1b1b` or `#f2f2f2`) so text stays readable.

### Group colours

Eleven families, each soft / base / deep. Only these are offered so every group stays in Booki's look:

| Family | Soft | Base | Deep |
|---|---|---|---|
| blue | `#8fc2ff` | `#0a84ff` | `#0050b3` |
| indigo | `#aeb3ff` | `#5e5ce6` | `#3634a3` |
| purple | `#dcb0f5` | `#bf5af2` | `#8944ab` |
| pink | `#ffadc0` | `#ff375f` | `#c21e4b` |
| red | `#ffaba3` | `#ff453a` | `#b3261e` |
| orange | `#ffcd8a` | `#ff9f0a` | `#c25e00` |
| yellow | `#fff09a` | `#ffd60a` | `#b38f00` |
| green | `#a6ecb6` | `#30d158` | `#248a3d` |
| teal | `#a8e6ef` | `#40c8e0` | `#0b7f8f` |
| sand | `#eadbc8` | `#c8a27c` | `#8a6a4a` |
| graphite | `#d1d1d6` | `#8e8e93` | `#3a3a3c` |

A group's glyph sits on its colour with `contrastOn()` ink. Without colour or glyph, a group tile shows a grid of its first four items.

### Neutrals

Dock, notch and menus (`skin.rs`), Fluent-based:

| Token | Light | Dark |
|---|---|---|
| `--bg` | `#f3f3f3` | `#202020` |
| `--surface-tint` | `#f4f4f7` | `#202024` |
| `--ink` | `#1b1b1b` | `#ffffff` |
| `--ink-2` | `#5d5d5d` | `#c5c5c5` |
| `--ink-3` | `#8a8a8a` | `#9a9a9a` |
| `--stroke` | `rgba(0,0,0,.0578)` | `rgba(255,255,255,.0698)` |
| `--hover` | `rgba(0,0,0,.0373)` | `rgba(255,255,255,.0605)` |

Settings uses its own warm neutrals (`app/src/bar/prefs/`), tinted toward brown (`rgba(40, 28, 16, …)` strokes):

| Token | Light | Dark |
|---|---|---|
| `--page-bg` | `#f4f2ef` | `#19181b` |
| `--side-bg` | `#ebe8e3` | `#141316` |
| `--card` | `#ffffff` | `#222125` |
| `--ink` | `#1f1c19` | `#f4f1ec` |
| `--ink-2` | `#6d675f` | `#aaa49c` |

### Settings page colours

Each Settings page has one hue (`--page-hue`) for its sidebar tile and section icons, so you always know where you are: Home = accent, Dock `#5e7bff`, Widgets `#ff4f7b`, Apps `#ff9a2e`, System `#8d8a93`. Section icons sit on a 15% tint of that hue.

### Widget colours

Widget tiles are a plate of the surface's own ink over the bar (9% ink in dark, 58% white in light), so they follow every finish and custom tint. Colour comes from each widget's accent (`--w-accent`, defaulting to the iOS system palette or the Booki accent).

## 4. Theme

Settings offers **System**, **Light**, **Dark** and **Auto** (`config.theme`, default `system`).

- `system`: no `data-theme` attribute; the `prefers-color-scheme` media query decides.
- `light` / `dark`: `data-theme` on `<html>` forces it.
- `auto`: light from 07:00 to 19:00, dark otherwise, re-checked every five minutes.
- With `colorSource: "windows"` and theme `system`, the dock and notch follow the **Windows mode** (taskbar, Start) rather than the app mode, because they sit where the taskbar does.
- Settings is an app window: its `system` theme follows the Windows **app** mode.
- A fill that forces its own ink (`surfaceForeground()`, for example a black fill or the taskbar colour) sets the dock and notch windows to the matching theme, so the bar, menus, flyouts and widget plates all agree with the fill.
- An explicit Light theme always paints a light dock. With `colorSource: "windows"`, the accent-taskbar fill applies only when the theme resolves dark.

Every surface (dock, notch, menus, widgets, Settings) must follow the same resolved theme. Mixed light and dark pieces on one screen are a bug, not a style. Marketing uses the light theme; the product keeps both.

High contrast (`forced-colors: active` or `data-high-contrast`) replaces every token with system colours (`Canvas`, `CanvasText`, `Highlight`). Reduced transparency (system setting or `reduceTransparency`) paints the Solid finish without rewriting the saved one.

## 5. Typography

| Token | Stack |
|---|---|
| Text | Booki Text (Inter 14), Segoe UI Variable Text, Segoe UI |
| Figures | Booki Display (Inter 32), Segoe UI Variable Display, Segoe UI |

- Booki brings Inter with it in four small cuts (`tools/fonts/make.py`); an alphabet they do not have is written by Windows with its own.
- Settings body text is 14/20, scaled by `--os-text-scale` (Windows Accessibility > Text size). The dock and widgets keep the sizes the user picked.
- Numbers that change (clock, timer, volume) use `font-variant-numeric: tabular-nums`.
- Presentation material (README stills, film) uses Inter, bundled under the SIL OFL in `tools/presentation/fonts/`, used only around the photographs of the banner.

## 6. Shape and spacing

| Token / setting | Value |
|---|---|
| `--r-control` | 4px in dock/menus, 8px in Settings |
| `--r-card` | 8px in dock surfaces, 14px in Settings cards |
| `--r-pill` | 999px |
| Dock tile radius (`cornerRadius`) | 12px default, 0 to 24 |
| Context menu | 12px radius, 5px padding |
| Icon size (`iconSize`) | 28 to 80px, step 4 |
| Item spacing (`spacing`) | 6px default, 0 to 20 |
| Magnification (`zoom`) | 125% default, 110 to 150% |
| Gap to the screen edge (`edgeGap`) | 12px default, 0 to 72 |
| Settings sidebar | 248px |

Nested shapes are concentric: a flyout or menu that sits on the bar uses a radius that matches the bar's curve. Widgets are tiles the height of an app icon in three widths: 1×1 gauges, 2×1 readouts, 3×1 cards.

## 7. Materials (styles)

One style for the dock, the notch and their flyouts (`config.surfaceStyle`, `skin.rs`, `app/src/win/material.rs`). Each must look different at a glance; the fill opacity over the blur is the main difference:

| Style | What it is | Fill opacity |
|---|---|---|
| **Taskbar** | The Windows 11 taskbar's acrylic, in its colour. Dock and taskbar match. | 0.82 |
| **Glass** (default) | Tinted acrylic. `materialStrength` 0 to 100 (default 60) sets how much colour covers the blur. | 0.20 + strength × 0.60 |
| **Solid** | Opaque, no effects. Also what reduced transparency paints. | 1 |

The two translucent styles sit on Windows' blur. On Windows 11 it is the system acrylic backdrop drawn through Windows.UI.Composition (a host backdrop brush clipped to the shape's exact rounded corners, `app/src/win/material.rs`); older systems fall back to blur-behind, inset from the corners. The fill is never thinner than its text needs over what can be behind it (`legibleAlpha`, 4.5:1): the desktop picture for a dock that steps aside for windows, anything at all for the rest. Flyouts never drop below 0.84 (`--panel-alpha`).

What opens on top of another surface (a menu over a group, a notice, a tip) has Booki's own text behind it, which Windows cannot blur. It uses `--over-fill` (0.92 or denser) and `--over-filter`, the page's own blur.

A surface is the blurred backdrop, one tint and one hairline: no sheen, no gloss gradient, no inner highlight. Settings uses Mica on Windows 11 (`body.settings-mica`) behind warm cards; that is the Settings window, not a dock style.

Older names (`acrylic`, `tinted`, `liquid`, `island`, `windows`, `mica`) are read as their closest current style and migrated on load. Do not add new style names without a sample in Settings that shows how they differ.

## 8. Motion

The same everywhere:

| Token | Value | Use |
|---|---|---|
| `--ease` / `--ease-out` | `cubic-bezier(0.23, 1, 0.32, 1)` | Default: strong ease-out |
| `--ease-in-out` | `cubic-bezier(0.77, 0, 0.175, 1)` | Things that leave and return |
| `--ease-bounce` | `cubic-bezier(0.34, 1.25, 0.5, 1)` | Small playful overshoot |
| `--notch-spring` | `linear(...)` spring | Notch shape morphs, 0.52s |
| `--dur-1` … `--dur-5` | 0.12, 0.15, 0.18, 0.22, 0.28s | By how much of the screen moves |

Rules:

- Motion explains where something came from. A surface grows out of the thing that opened it; it does not appear from somewhere else.
- **The notch and the dock are one object.** When the dock opens from the notch, or from a live activity in the notch, the capsule stretches into the bar along the dock's edge. It must not read as a second element rising from below. The notch reports its settled shape (`booki://notch-shape`); while it shows a live activity or its card, `src/dock/autohide.js` starts the reveal clipped to that capsule and grows it to the bar over 0.46s. An idle notch keeps the genie.
- Shape changes (tab → live activity → card) change the pill's own size on the spring curve; content layers cross-fade inside it.
- Magnification styles: Spring (default), Smooth, Off.
- `prefers-reduced-motion` cuts every animation to an instant change and stops the level meter. Keep that rule global.

## 9. Components

### Dock

A single bar on any screen edge (`bottom` default), 8px × 10px padding, items with `--gap` spacing. Pinned apps, folders, files and websites, groups, widgets and running apps. Running apps show a small indicator; apps asking for attention flash their tile. Smart auto-hide (default) keeps the dock visible on the desktop and tucks it into the notch when a window covers its area.

### Notch

The small window that stands for the dock while it is tucked away. Click to bring the dock back; drag it to another edge to move both. Three shapes (`notchMode`, `app/src/bar/pill.rs`):

| Shape | At rest | Live activity | Card (hover) |
|---|---|---|---|
| `attached` (default) | Tab flush to the edge, 118 × 13px | 150 × 18px | 300 × 54px glance of what is playing (or the time) |
| `floating` | Same pill, off the edge, with a soft shadow | same | same |
| `smart` | 18px dot | 112 × 24px capsule | 300 × 54px, 22px radius |

Vertical edges swap width and height; the live card exists only on horizontal edges. The dot and tab must always be drawn whole, never clipped by their window. The tab, live capsule and dot use the denser panel fill and no native blur (Windows' blur rectangle, inset from the rounded corners, split them into two bands); only the card and the toast ask for the blur.

Live activities (`act-*` classes): media (cover art + three-bar level meter in the accent), focus timer (progress ring + time), volume (ring + level), done (accent dot + text), low battery (red dot + red text).

### Widgets

Clock, calendar, weather, system (CPU, memory, disk, network), battery, media, volume, notes, clipboard and focus (timer + tasks). Tiles in 1×1, 2×1 and 3×1 widths. Double-click opens configuration or the widget's panel.

### Menus and flyouts

The fill and blur of what floats on top (`--over-fill`, `--over-filter`), 12px radius, thin dividers between sections instead of titles. A pin has the same menu on the bar and inside a group, where it opens at the pointer.

### Notices

One line beside the bar for everything (`app/src/bar/notes.rs`): an icon, what happened, a quieter detail and its buttons. What can be undone is done at once and offered back, never asked first; only what nothing brings back is a question. With a group open the notice goes beside it.

### Settings

Five pages: **Home, Dock, Widgets, Apps, System**. The dock is the hero, shown live on a small desktop scene. Everything else sits on calm cards with clear section headers and the page hue.

Interaction preferences that are part of the identity:

- Edit **in place**. A group opens in the same space it occupies (the dock strip becomes its members); profiles open in place of their list. Avoid panels that unfold downward.
- Drag out to remove, drag in to add. Resting on a group opens it so you can drop between its members.
- One clear way to add things, with search.

## 10. Voice and copy

- Short, plain sentences. Say what happens, not how clever it is.
- Product and repository communication in English; interface strings in five languages: English, Spanish, Portuguese, French and German (`data/locales`, one file each). Every user-facing string comes from there and `npm run check:i18n`.
- No invented claims, metrics or testimonials. Screenshots say when they show sample data or an unreleased build.
- The tagline: **"Your desktop, calmer."**

## 11. Presentation material

- White backgrounds, near-black `#1d1d1f` headlines, neutral `#6e6e73` supporting copy, warm tones from the capybara used sparingly.
- Show the real interface in its light theme with sample data. Pictures are taken of Booki on Windows, never of a drawing of it.
- Soft shadows, gentle camera movement, fades to white. One clear idea per scene.
- Finished media lives in `docs/presentation/`; they are made with `tools/presentation/pictures.mjs` and `clips.py`, on the desktops of `grounds.mjs`.

## 12. Before shipping UI

- It looks right in light, dark and system themes, in Taskbar, Glass and Solid, and on all four edges.
- It works with high contrast, reduced transparency and reduced motion.
- Keyboard focus is visible (`:focus-visible` outline in `--ink`).
- New colours come from the tokens or palettes above. New surfaces reuse `--surf-*` / `--panel-*`.
- This page and the shipped identity take precedence over generic design advice.
