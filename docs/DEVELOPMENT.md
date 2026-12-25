# Building Booki

Booki is Rust: Win32, Direct2D, DirectWrite and Windows' compositor. What it draws is in `app/src/bar/`, Settings in `app/src/bar/prefs/`, and what follows the PC beside them. Its icon by the clock, shortcuts, log and updates are in `app/src/host/`, its installer in `app/installer/booki.nsi`. There is no framework under it. The texts of the five languages and the drawings of the icons live in `data/`; `npm run bar:assets` writes the copy Rust reads.

```bash
npm ci
npm run check:all    # texts, drawings, versions and scripts
cargo test --manifest-path app/Cargo.toml --lib   # also on Linux
cargo run --manifest-path app/Cargo.toml                # Booki, on Windows (BOOKI_EDITION=dev: beside the installed one)
node scripts/package.mjs --target x86_64-pc-windows-msvc # its installer, with NSIS
```

What is drawn is looked at on a real Windows: `scripts/bar-windows.ps1`, `prefs-windows.ps1` and `stress-windows.ps1` open Booki, use it with the mouse, the keyboard and a screen reader's eyes, and keep pictures.

UI changes follow the [visual identity and design system](brand/README.md).

README images and clips are photographs of Booki on a real Windows, with made-up notes, tasks and readings: `scripts/readme-windows.ps1` takes them and [tools/presentation](../tools/presentation/pictures.mjs) cuts them. The faces of the Assistant are the drawings of `app/src/bar/capy.rs`, filmed by `tools/presentation/faces.mjs`; all of her, with her poses and what she does, is `data/rig.js`, filmed by `tools/presentation/moves.mjs`. The icons of other programs belong to their owners and do not imply endorsement.

To audit the current public release without running its installers:

```bash
node scripts/audit-release.mjs /absolute/path/to/release-audit
```

This downloads the public assets, checks GitHub hashes, verifies updater signatures using Booki's configured public key, and validates the manifest and installer containers. It does not verify Windows runtime behavior or Authenticode.

Releases are built from version tags through [release.yml](../.github/workflows/release.yml). Publishing requires the complete signed updater asset set and matching versions. The workflow uploads and re-downloads the draft assets for integrity checks before publication. The two previous versions stay public so you can go back: uninstall the current one first, your settings are kept.
