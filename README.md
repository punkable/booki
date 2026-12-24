<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/presentation/banner-dark.jpg" />
    <img src="docs/presentation/banner-light.jpg" width="1000" alt="Booki, a light dock for Windows, made in Rust, with its bar of apps, a group, a folder and live widgets" />
  </picture>
</p>

<h1 align="center">Booki</h1>

<p align="center"><strong>A light dock for Windows, made in Rust.</strong><br/>
Your apps, folders and live widgets in one bar, on any edge of any screen, for about 10 MB of memory.<br/>
Free, open source, no account. For Windows 10 and 11.</p>

<!-- booki:download:start -->
<p align="center">
  <a href="https://github.com/punkable/booki/releases/download/v2.0.0/Booki_2.0.0_x64-setup.exe"><b>Download for Windows v2.0.0 (x64)</b></a> ·
  <a href="https://github.com/punkable/booki/releases/download/v2.0.0/Booki_2.0.0_arm64-setup.exe">ARM64</a> ·
  <a href="https://github.com/punkable/booki/releases/download/v2.0.0/Booki_2.0.0_x64_en-US.msi">MSI x64</a> ·
  <a href="docs/releases/v2.0.0.md">What's new v2.0.0</a>
</p>
<!-- booki:download:end -->

<p align="center">
  <a href="https://github.com/punkable/booki/releases/latest"><img src="https://img.shields.io/github/v/release/punkable/booki?label=latest&style=flat-square&color=dfaa75" alt="Latest release" /></a>
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078d4?style=flat-square" alt="Windows 10 and 11" />
  <a href="#a-light-dock-made-in-rust"><img src="https://img.shields.io/badge/dock%20and%20engine-Rust-b7410e?style=flat-square&logo=rust&logoColor=white" alt="Dock and engine in Rust" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-lightgrey?style=flat-square" alt="MIT license" /></a>
</p>

<p align="center">
  <a href="#what-booki-includes">Features</a> ·
  <a href="#a-light-dock-made-in-rust">Made in Rust</a> ·
  <a href="#get-started">Get started</a> ·
  <a href="#everyday-controls">Controls</a> ·
  <a href="#privacy-and-your-data">Privacy</a> ·
  <a href="#development">Build from source</a>
</p>

<p align="center"><img src="docs/presentation/hero-real-en.jpg" width="1000" alt="Booki on a laptop: the dock over a mountain wallpaper with an open group of clock, battery, devices, system, focus and weather widgets" /></p>

## What Booki includes

<p align="center"><img src="docs/presentation/features-en.jpg" width="1000" alt="Groups with their own colour, folders by date, a photo gallery, the notch with a song and two agents, the launcher solving 15% of 80, device batteries, and the appearance options" /></p>

| | |
|---|---|
| **Dock** | Pin apps, folders, files, websites and widgets. Icons grow under the pointer, open apps show dots and waiting notifications can show a number. It hides when a window needs the space, or never. |
| **Groups** | Drop one app on another. Give the group a colour and an icon, open everything in it at once, or give it a shortcut. |
| **Folders** | Open in the dock as icons, a list with dates and sizes, or a gallery. Search, look inside subfolders and drag files out. |
| **Widgets** | Clock, calendar, weather, media, volume, system, battery, devices, Wi-Fi, Bluetooth, app updates, focus timer and tasks, notes, clipboard history, collector and AI usage. |
| **Notch** | While the dock is hidden: the song, a timer, volume, battery, downloads, the microphone or camera in use, files you left on it and AI agents at work. |
| **Launcher** | `Ctrl` + `Alt` + `Space`: apps, windows, files, sums and conversions, and actions such as lock, mute or start focusing. |
| **Profiles** | A dock for work and another for play, switched by hand, by the hour or when you connect a monitor. |
| **Look** | Taskbar, glass or solid. Light or dark. Themes made of your wallpaper's colours, Booki's own, or any colour on the screen. |
| **Plugins** | Optional: video and audio downloads, app updates, temperatures and fans, USB headset battery and RGB lighting. Sends files with Blip and dictates with Hex if you have them. Nothing is installed until you ask. |

Booki speaks English, Spanish, Portuguese, French and German.

### It learns, and it stays on your PC

- The launcher puts first what you usually open with those letters.
- The notch opens sooner where you use it and stops insisting where you close it.
- Home suggests apps you use a lot, ones you no longer open and ones you always open together.
- Apps you uninstall leave the dock, with an undo, and apps that an update moved are found again.

None of it leaves your computer. Suggestions and the notch each have a switch in Settings, and their history can be cleared there.

## A light dock, made in Rust

<p align="center"><img src="docs/presentation/engine-en.jpg" width="1000" alt="A light dock, made in Rust: what Rust follows all day, the dock it draws, and what it weighs" /></p>

- **Rust does the watching.** Open windows, music, volume, batteries, Do not disturb, profiles, reminders, updates and what Booki learns are followed by one Rust process. It wakes up when Windows says something changed, not on a timer.
- **Rust draws the dock, the notch and most of what they open**: menus, notices, groups and folders, the notch's card, the launcher and the panels of music, volume, clipboard, battery, devices, system and clock, with Direct2D and Windows' own compositor. There is no web page behind them.
- **What is still a page comes and goes.** The other panels (notes, weather, focus, AI usage, updates, Collector) and Settings are loaded when you open one and leave when you are done, so at rest Booki is a single process.
- **Small to install.** One installer of about 4 MB, for you only, with nothing else to add.

**Is all of it Rust?** No, and here is what is and what is not. About two thirds of Booki's own code is Rust.

| Rust | Still a web page |
|---|---|
| The engine that follows your PC and what Booki learns | Settings |
| The dock and the notch | The panels of notes, weather, focus, AI usage, app updates and the Collector |
| Menus, notices, groups, folders and the launcher | Adding things to the dock and arranging it by hand |
| The panels of music, volume, clipboard, battery, devices, system and clock | The earlier dock, kept as a spare for a PC where the new one does not draw well |

Measured on a real Windows with six apps and two widgets: **9.4 MB** with the dock in sight and **7.1 MB** tucked away, in one process. The same dock drawn by a web page took 77.5 MB in seven. Menus, groups and folders open in that same process. While one of the other panels is open the browser that shows it is loaded, about 90 MB more, and leaves 45 seconds after you close it. You can [measure it yourself](scripts/weigh-windows.ps1).

## See it move

<p align="center"><img src="docs/presentation/clip-folders.webp" width="900" alt="A group opens from the dock, then Downloads sorted by date, then a folder of photos as a gallery" /></p>

<p align="center"><sub>Groups and folders open from their icon.</sub></p>

<p align="center"><img src="docs/presentation/clip-notch.webp" width="760" alt="The pointer passes by the notch and nothing happens; when it stops there the notch opens one line, then the song and two agents at work" /></p>

<p align="center"><sub>The notch ignores a passing pointer. Stop on it and it opens, one line first.</sub></p>

<p align="center"><img src="docs/presentation/clip-magnify.webp" width="900" alt="The pointer moves along the Booki dock and the icons grow and settle under it" /></p>

<p align="center"><sub>Icons grow in place as you move along the bar.</sub></p>

<!-- booki:news:start -->
## What's new in 2.0.0

The dock, redrawn in Rust: lighter, quieter, and it learns how you work

- About two thirds of Booki’s code is Rust now: the engine, the dock, the notch and almost everything they open. Settings and the larger panels (notes, weather, focus, AI usage, updates and the Collector) are still web pages, loaded only while you use them. The earlier web dock stays as a spare, in case the new one does not draw well on a PC.
- Rust now draws the dock, the notch and almost everything they open, with Windows’ own compositor: menus, notices, groups and folders, the notch’s card, the launcher and the panels of music, volume, clipboard, battery, devices, system and clock. At rest Booki is a single process, and opening them no longer changes that. If it does not look right on your PC, Settings → System goes back to the earlier one.
- Rust follows by itself the windows, the pinned apps, AI usage, updates and when the dock steps aside. The interface only paints what changes.
- An open app is recognised by its program and not by the title of its window: a song playing or an open file no longer make it look closed, or open twice.
- When the dock hides, it gives back the memory it does not need.
- Appearance is new: themes made from the colours of your wallpaper, tried on by hovering, your own colour with a strip or a dropper, and what people change most in plain sight.
- If an app is uninstalled or moves, Booki sorts it out without interrupting you and writes it down in Settings › Notices, with a button to bring it back. You also choose there what may notify you.
- Booki learns which app you use at each hour and which one you open next, and offers it at the end of the dock. It stays on your PC: see it, turn it off or erase it in Settings › Learning.
- The battery of AirPods and Beats, each side and the case, and headphones connect from the volume panel.
- Settings is arranged in categories, each page with its colour. Apps & folders and Widgets are new.
- Profiles and backups have a page of their own, and Home, Dock and Notch show with pictures what each choice changes.
- Updates for your apps show their icon, with the parts of Windows apart.
- Optional: with your own OpenCode Go plan, ask Booki in your own words to arrange the dock. You see the changes before accepting them and can undo them.
- The AI usage widget reads Codex again, and now OpenCode too.
- Blip also works if you installed it from the Microsoft Store, and an app you decide to keep no longer disappears again.
- What hides from screen captures no longer leaves its glass behind, a crowded dock shrinks until everything fits, and screen readers read and press the dock, its menus and its panels.

[Full release notes](docs/releases/v2.0.0.md)
<!-- booki:news:end -->

## Get started

1. Install the **x64** build for an Intel or AMD PC, or **ARM64** for Windows on Arm. The installer is per user and fetches WebView2 if needed.
2. Drag apps and folders from the desktop or Explorer onto the bar, or open **Settings → Apps & folders → Add apps**.
3. Drop one app on another to make a group. Hover over the end of the bar to add a widget.
4. Right-click the bar for everything else.

Windows may show a SmartScreen warning because the installers do not have Authenticode signatures. Booki verifies updater signatures before applying an update. Your pins and settings carry over.

## A closer look

<details>
<summary><b>Settings</b></summary>

<p align="center"><img src="docs/presentation/settings-en.jpg" width="1000" alt="Current Booki Settings home with example dock" /></p>

**Home** shows your dock and how it is set up; every tile leads to where it is changed. **Dock** is when it hides and where it lives, **Notch** what it tells you, **Appearance** how everything looks. The search box finds any setting.

<p align="center"><img src="docs/presentation/clip-gallery.webp" width="900" alt="In Booki's Widgets settings, Add widget opens the gallery, Weather is added and its colour is changed with a live preview" /></p>

**Widgets** opens the gallery and configures each copy separately.

</details>

<details>
<summary><b>Groups and widgets</b></summary>

<p align="center"><img src="docs/presentation/groups-en.jpg" width="1000" alt="Booki group flyout with search, selectable density and example app icons" /></p>

Start typing to find something inside a group. `Ctrl` + wheel changes the size of its icons.

<p align="center"><img src="docs/presentation/clip-widgets.webp" width="900" alt="Clicking the Devices widget opens a panel with the battery of a mouse, a keyboard and headphones" /></p>

<p align="center"><img src="docs/presentation/widgets-en.jpg" width="1000" alt="Booki live widget panel and Collector session queue" /></p>

Pin a specific headset to keep it separate from other devices. Filter the gallery to **Unpinned** or search for Bluetooth to find the card.

</details>

<details>
<summary><b>Dark mode and materials</b></summary>

<p align="center"><img src="docs/presentation/dark-en.jpg" width="1000" alt="Booki Appearance settings in dark mode" /></p>

<p align="center"><img src="docs/presentation/hero-en.jpg" width="1000" alt="Booki dock with example apps, a group, clock, system readings, focus timer and Collector" /></p>

In **Appearance**, select **Glass** and try a material and opacity together. **Apply** saves the pair. **Cancel** restores your previous settings. The preview simulates the tint. Windows draws the actual backdrop.

| Material | What appears behind the dock |
|---|---|
| Glass | A rounded composition backdrop where supported, with blur as a fallback |
| Mica | A system background based on the wallpaper and theme |
| Acrylic | A system backdrop that blurs the windows behind the dock |
| Translucent | Tint with no native blur |

Mica and Acrylic require Windows 11 build 22621 or newer and enabled system transparency. On older builds Booki requests blur instead. Reduced transparency uses an opaque fill.

</details>

<details>
<summary><b>The notch and AI agents</b></summary>

<p align="center"><img src="docs/presentation/island-en.jpg" width="1000" alt="The Booki notch at rest with music, opened to one line, and in full with the song and two agents at work" /></p>

Supported agents at work are listed when you open the notch and never show up by themselves. Set separate rules for maximized windows and playing video. In full screen, choose whether a critical battery can interrupt you. If a player does not publish its playback status to Windows, automatic detection can miss it.

The optional AI widget shows **Activity**, **Usage** or both. Activity lists recognized desktop windows, including ChatGPT, Claude, OpenCode and Hermes Agent; select a row to return to its window. It omits window titles and conversation text. A recognized window does not imply access to usage data or agent progress.

<p align="center"><img src="docs/presentation/privacy-en.jpg" width="1000" alt="AI usage stays on your PC: Booki reads only local session logs, Claude Code's status line if you opt in, agent event kinds and file sizes; never sign-ins, tokens, credential files, the network or made-up quotas. The actual AI usage panel sits in the middle." /></p>

</details>

<!-- booki:media:start -->
<p align="center"><sub>Source frontend captures for v2.0.0, with example data. Native Windows blur requires an in-app check.</sub></p>
<!-- booki:media:end -->

## Everyday controls

| Action | Result |
|---|---|
| Click a pin | Launch it or focus its window |
| Drag desktop → dock | Pin an app, folder, file or image; ordinary pinning preserves the original |
| Drop a pin on the removal target | Unpin with Undo, or confirm a desktop shortcut move |
| Drop an app that is already pinned | Moves it instead of adding it twice |
| Release away from the target and the bar | Keep the pin |
| Right-click the dock | Add items, choose a profile or open Settings |
| Middle-click a pin | Reveal its location in Explorer |
| Click a widget | Open its details or controls |
| Right-click a widget, or its gear | Open the settings of that copy |
| Open all, in a group | Start everything in it; right-click → **Open all with one click** makes it the click (`Shift` looks inside) |
| Right-click a group → Customize | Edit name, icon and color; expand a picker only when needed, then Apply or Cancel |
| `Ctrl` + wheel over a widget | Change its look |
| Drop files on the notch | Keep them there and drag them out later, or hold them over **To the dock** |
| Write a task ending in a time (`Call Ana 17:30`) | Get a reminder; click its bell to repeat it on some days |
| Drag the song's progress bar | Move through the song, in the notch card or the Media panel, if the player allows it |
| `Ctrl` + wheel inside a group | Switch between list and icon sizes |
| Drag from a group | See the shortcut and destination; `Escape` cancels |
| `Ctrl` + `Alt` + `Space` | Search apps, windows and files; do a sum or a conversion (`15% of 80`, `10 km to miles`); lock, sleep, mute, Do not disturb, switch profile or start focusing by name |
| `Alt` + `1…9` | Launch the corresponding pin; the modifier is configurable |
| Your own shortcut | Open any group, widget or app from anywhere; record it in its Settings page |
| Push the cursor to the edge | Reveal a hidden dock when edge/hover behavior is enabled |
| Wheel over Media, if enabled | Change system volume |
| Hover a widget | Its hint lists the details (every device's battery, every AI usage window and when it resets) |

Collector supports video, audio, files and galleries: paste one link per line to queue several. Its gear opens folder, format and quality preferences, also available in Widgets and Plugins. The queue and results last until Booki closes.

## Privacy and your data

- No telemetry, accounts or cloud synchronization. Configuration lives at `%APPDATA%\Booki\config.json`, with a safety backup.
- Network requests are limited to update checks/downloads and website favicons, plus features you explicitly enable: Open-Meteo weather after choosing a city (never your device location), plugin downloads from their official release pages (each checked against a SHA-256 checksum pinned in Booki's source), and the Assistant with your own OpenCode Go plan. The AI usage widget makes no network requests of its own; it shows your OpenCode Go quota only if you connected the Assistant.
- The AI usage widget only reads, read-only, the local session logs of Claude Code (`~/.claude/projects`) and Codex (`~/.codex/sessions` and `archived_sessions`, or `CODEX_HOME`), and asks OpenCode's local database for times and token counts, nothing else. For Cursor it only checks that its folder exists. Booki never reads, uses, stores or sends sign-ins, tokens or credential files, keeps no message content and makes no network request for it. Claude's logs hold no plan limits, so the widget shows tokens used; Codex's logs include its plan percentages; a missing allowance is shown as unknown, never estimated.
- Optional, off by default: **Real Claude plan usage** lets Claude Code pass its 5-hour and 7-day percentages to Booki through its status line (your own status line keeps running), and **Exact agent states** adds a Booki hook to Claude Code, Codex, Gemini CLI or Cursor so the notch knows when an agent is working, waiting for permission or done. Booki only writes those percentages and event kinds to `%LOCALAPPDATA%\Booki\agents`, backs up each agent's config once and removes only its own entries when you turn it off. No credentials, no network.
- Optional, off until you connect it: the **Assistant** arranges your dock from a request in your own words. Only when you ask, OpenCode and the model's provider receive that request, the names of what is on your dock and of the apps you use most, and how the dock looks; it asks you before sending the names of the others, and never sends paths, files, notes or what you do in your apps. Settings shows it with your real data, before you connect too. Nothing changes until you accept. Your key is kept in Windows Credential Manager and sent only to `opencode.ai`. Models processed outside Europe and the United States, such as DeepSeek, stay off until you accept a warning. Details in the [terms of use](TERMS.md#4-optional-connections-to-other-services).
- **Learning** notes which app you use and at what hour, for four weeks, in one file on your PC, to suggest the next one. Never titles, files or websites. Settings › Learning shows what it knows, turns it off and erases it.
- Optional, off by default: **Windows notifications on the notch** reads the notification centre while it is on, and shows only the apps you choose. Booki keeps the text in memory only: it is not saved, logged or sent.
- The launcher finds files by asking the index Windows already keeps on your PC. Booki builds no index and saves no searches; sums and conversions are worked out on your PC.
- The notch can say which app is using the microphone or the camera. Windows keeps that list in its privacy settings; Booki reads only the app's name, never sound or image. The notch's file tray keeps the location of the files you drop on it, not copies.
- Device batteries come from Windows itself, from Logitech receivers over USB, and, if you installed it, from HeadsetControl running on your PC. Nothing leaves your computer.
- Plugins live in `%LOCALAPPDATA%\Booki\plugins`; removing one in Settings deletes its folder. Booki tells you when a newer pinned version is available, and updating keeps your widgets as they are. They are independent third-party tools under their own licenses, installed only when you choose to; you are responsible for using them lawfully. See the [terms of use](TERMS.md).
- App recommendations read Windows' local usage record and local successful Booki launches (`app-usage.json`). Usage is not uploaded.
- Clipboard history is local, including the pictures you copy (up to 96 MB; **Keep images** turns them off). Restart persistence is off by default; when enabled, it is protected for your Windows user and can expire.
- Compatible captures hide the dock by default. Enable **Visible in captures** in Settings when recording it.
- Uninstall preserves settings unless you select **Delete app data**. Normal uninstall removes the startup entry and Explorer shell actions.

<!-- booki:history:start -->
## Recent updates

| Version | What changed |
|---|---|
| [1.5.0](docs/releases/v1.5.0.md) | Blip and Hex, menus you can read and batteries you can trust |
| [1.4.0](docs/releases/v1.4.0.md) | Better looking, quieter and attentive to how you use it |
| [1.3.0](docs/releases/v1.3.0.md) | A dock that tells you, reminds you and finds things |

[All published releases](https://github.com/punkable/booki/releases)
<!-- booki:history:end -->

## Support

Booki is free and open source (MIT), by **[Punkable](https://github.com/punkable)** ([@0xPunki](https://x.com/0xPunki)).

Donations are optional:

| | Network | Address |
|---|---------|---------|
| <img src="assets/brand/svg/bitcoin.svg" alt="Bitcoin" width="28" height="28" /> | **Bitcoin** | `bc1pltth9wcqnctc2nqa6he6puqpqs83a2rdkxhyk8gk53uvk6v2mnustsq7t3` |
| <img src="assets/brand/svg/solana.svg" alt="Solana" width="28" height="22" /> | **Solana** | `JCRkiVEm5sPBNnna1j16CRu5E4VeNWtoj6TThxmVFB4W` |

Questions or bugs: **[punkable@protonmail.com](mailto:punkable@protonmail.com)** or open an issue. See [SECURITY.md](SECURITY.md) for vulnerabilities.

## Development

Booki's engine is Rust, on Tauri 2 and Win32 (`src-tauri/`). It also draws the dock, the notch, their menus, notices, groups, folders and the launcher, with Direct2D and Windows' compositor (`src-tauri/src/bar/`). The larger widget panels and Settings are pages (plain JavaScript and React) shown by WebView2, and exist only while they are open. Linux/macOS can preview the frontend with sample data; native behavior requires Windows and WebView2.

```bash
npm ci
npm run dev          # browser preview at http://localhost:1420
npm run check:all    # contracts, build and functional tests
npm run tauri:dev    # native app on Windows with Rust installed
npm run tauri:build  # Windows packages
```

UI changes follow the [visual identity and design system](docs/brand/README.md).

README images and clips are recorded from the real frontend with sample data by [tools/presentation](tools/presentation/README.md) (`stills.mjs`, `showcase.mjs`, `clips.mjs`, `desktop.mjs`); finished media live in `docs/presentation/`. Desktop wallpapers and sample pictures are photos from [Unsplash](https://unsplash.com) (Unsplash License); app marks come from [Simple Icons](https://simpleicons.org) and belong to their owners. They illustrate apps Booki can pin and do not imply endorsement.

To audit the current public release without running its installers:

```bash
node scripts/audit-release.mjs /absolute/path/to/release-audit
```

This downloads the public assets, checks GitHub hashes, verifies updater signatures using Booki's configured public key, and validates the manifest and installer containers. It does not verify Windows runtime behavior or Authenticode.

Releases are built from version tags through [release.yml](.github/workflows/release.yml). Publishing requires the complete signed updater asset set and matching versions. The workflow uploads and re-downloads the draft assets for integrity checks before publication. The two previous versions stay public so you can go back: uninstall the current one first, your settings are kept.

## Meet Booki

<p align="center">
  <img src="docs/mascot/happy-motion.webp" width="100" alt="Booki nods hello" />
  <img src="docs/mascot/content-motion.webp" width="100" alt="Content" />
  <img src="docs/mascot/excited-motion.webp" width="100" alt="Excited" />
  <img src="docs/mascot/surprised.webp" width="100" alt="Surprised" />
  <img src="docs/mascot/sad.webp" width="100" alt="Sad" />
</p>

The [Blender portraits](tools/mascot/README.md) are documentation artwork. The app and installers use the original 2D capybara.

## License and credits

[Fluent System Icons](https://github.com/microsoft/fluentui-system-icons) © Microsoft Corporation, [MIT](assets/licenses/fluent-system-icons.txt).

[MIT](LICENSE) · [Terms of use and plugin notice](TERMS.md). Booki by [Punkable](https://github.com/punkable) · [@0xPunki](https://x.com/0xPunki).

Emoji artwork: [Fluent Emoji](https://github.com/microsoft/fluentui-emoji) © Microsoft, MIT. AI provider logos: [LobeHub Icons](https://github.com/lobehub/lobe-icons) (MIT); the marks belong to their owners. Device glyphs: [Lucide](https://lucide.dev/) (ISC). Optional city weather: [Open-Meteo](https://open-meteo.com/). The presentation uses the official Booki logo, [Inter](tools/presentation/fonts/OFL.txt) under the SIL Open Font License, and no third-party music. See the [visual identity guidelines](docs/brand/README.md).
