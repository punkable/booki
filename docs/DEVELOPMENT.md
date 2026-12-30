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

## Booki 3 and the optional media alpha

Build the normal Booki installer for existing users. Pulso and Estudio install on demand in the current Booki profile. The [Windows upgrade test](../.github/workflows/media-preview.yml) exercises the update from 2.7.1 with synthetic settings. It does not distribute a second dock.

The media repository uses public GitHub prereleases for 0.x. A release carries both components for x64 and ARM64. Each executable has a manifest and a detached signature. The host checks the signature, product, architecture, version, protocol, minimum host version, file size, SHA-256 and startup handshake. It downloads only from a versioned GitHub release path. A stable release takes precedence over previews.

1. Review both source trees, check the Windows jobs, and match the media commit to the tested revision. Integrate reviewed changes on the two main branches before signing.
2. Run [Prepare signed media components](../.github/workflows/media-package.yml) on Booki main with the full reviewed media commit. Keep the signing key in Actions. Check the artifact digest and extract the signed files into a new empty directory outside both checkouts.
3. With the clean media checkout at the reviewed commit beside Booki, use the commands below from the Booki repository. The draft command checks the twelve files, uploads a prerelease draft and downloads it for comparison. The publish command makes the checked draft public. Run it only with release approval.
4. Run the normal Booki release workflow for the matching version. Validate the two installers, updater feed and signatures with `node scripts/audit-release.mjs <empty-directory>`. Check the normal update and both optional installs on a clean Windows machine. Do not include private app data in release assets or issue reports.

```sh
node scripts/publish-media.mjs draft "$SIGNED_DIR" "$MEDIA_VERSION" "$MEDIA_COMMIT"
node scripts/publish-media.mjs publish "$SIGNED_DIR" "$MEDIA_VERSION" "$MEDIA_COMMIT"
node scripts/publish-media.mjs audit "$SIGNED_DIR" "$MEDIA_VERSION" "$MEDIA_COMMIT"
```

## Pulse preview on Windows 11 x64

The integration branch pins [Pulse Ligero](https://github.com/punkable/booki-pulso/tree/684b938cc823747012fe5c325fd9e5ac8b6fd920). Build that revision using its default `build-camera.ps1`. Set `BOOKI_PULSE_SHA256` to the SHA-256 of that reviewed executable when compiling Booki, and put the same executable in `media/booki-pulse.exe` next to the dock. The stable build leaves this opt-in unset. The preview workflow is manual.

Enable Pulse under Plugins. A private mic check, light noise suppression and the optional camera all work without a virtual audio driver. The two advanced voice profiles appear after downloading [Advanced voice](https://github.com/punkable/booki-pulso/releases/tag/pulse-voice-preview-1) in Pulse settings or importing the original ZIP under advanced settings. Choose the profile before opening Pulse. To remove the optional executable, select Light, close the panel and use Remove filters under advanced settings. This leaves the camera models, driver and personal preferences alone.

The optional ZIP contains the full preview worker with DeepFilterNet3. Booki checks the exact package size and digest, streams one fixed entry to a temporary file, validates it and replaces the cached worker atomically. Each launch verifies the selected executable again. The cache is under the local application's `plugins/pulse/voice` directory. An advanced profile with a missing or invalid worker requires a verified download or an explicit switch to Light. The release tag stays outside the version namespace of the legacy recorder and editor.

Test the network and local import separately. The latter takes the original ZIP via `PULSE_TEST_ARCHIVE`. Neither test starts the executable or activates sensors.

```sh
cargo test --manifest-path app/Cargo.toml --lib voice_pack
cargo test --manifest-path app/Cargo.toml --lib downloads_the_exact_public_voice_archive -- --ignored
cargo test --manifest-path app/Cargo.toml --lib installs_exact_release_offline -- --ignored
```
