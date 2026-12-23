import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { privateThings } from "./check-publication.mjs";
import { releaseVisibility } from "./release-visibility.mjs";

const script = join(dirname(fileURLToPath(import.meta.url)), "prepare-release.mjs");
function fixture() {
  const dir = mkdtempSync(join(tmpdir(), "booki-release-validation-"));
  const version = "1.2.3";
  writeFileSync(join(dir, "package.json"), JSON.stringify({ version }));
  for (const [target, arch] of [["x86_64-pc-windows-msvc", "x64"], ["aarch64-pc-windows-msvc", "arm64"]]) {
    const nsis = join(dir, "src-tauri", "target", target, "release", "bundle", "nsis");
    mkdirSync(nsis, { recursive: true });
    writeFileSync(join(nsis, `Booki_${version}_${arch}-setup.exe`), arch);
    writeFileSync(join(nsis, `Booki_${version}_${arch}-setup.exe.sig`), `signature-${arch}`);
  }
  const msi = join(dir, "src-tauri", "target", "x86_64-pc-windows-msvc", "release", "bundle", "msi");
  mkdirSync(msi, { recursive: true });
  writeFileSync(join(msi, `Booki_${version}_x64_en-US.msi`), "msi");
  return { dir, version };
}
function cleanup(dir) {
  if (!dir.startsWith(join(tmpdir(), "booki-release-validation-"))) throw new Error("Unsafe fixture path.");
  rmSync(dir, { recursive: true, force: true });
}
test("release manifest contains signed updates for both Windows architectures", () => {
  const { dir } = fixture();
  try {
    execFileSync(process.execPath, [script], { cwd: dir });
    const manifest = JSON.parse(readFileSync(join(dir, "dist", "release-assets", "latest.json"), "utf8"));
    assert.equal(manifest.version, "1.2.3");
    assert.equal(manifest.platforms["windows-x86_64"].signature, "signature-x64");
    assert.equal(manifest.platforms["windows-aarch64"].signature, "signature-arm64");
    assert.match(manifest.platforms["windows-aarch64"].url, /releases\/download\/v1\.2\.3\//);
  } finally { cleanup(dir); }
});
test("missing updater signature blocks release preparation", () => {
  const { dir, version } = fixture();
  try {
    rmSync(join(dir, "src-tauri", "target", "aarch64-pc-windows-msvc", "release", "bundle", "nsis", `Booki_${version}_arm64-setup.exe.sig`));
    assert.throws(() => execFileSync(process.execPath, [script], { cwd: dir, stdio: "pipe" }), /Missing/);
  } finally { cleanup(dir); }
});

test("bundle validation requires configured MSI languages and rejects an extra edition", () => {
  const { dir, version } = fixture();
  const validator = join(dirname(script), 'check-bundles.mjs');
  try {
    writeFileSync(join(dir,'src-tauri','tauri.conf.json'),JSON.stringify({bundle:{windows:{wix:{language:['en-US','es-ES']}}}}));
    assert.throws(() => execFileSync(process.execPath,[validator,'x64'],{cwd:dir,stdio:'pipe'}),/Missing/);
    const folder=join(dir,'src-tauri','target','x86_64-pc-windows-msvc','release','bundle','msi');
    writeFileSync(join(folder,`Booki_${version}_x64_es-ES.msi`),'Spanish fixture');
    execFileSync(process.execPath,[validator,'x64'],{cwd:dir});
    writeFileSync(join(folder,`Booki Dev_${version}_x64_es-ES.msi`),'wrong edition');
    assert.throws(() => execFileSync(process.execPath,[validator,'x64'],{cwd:dir,stdio:'pipe'}),/Mixed or stale/);
  } finally { cleanup(dir); }
});

test("the newest three versions stay public and older ones are withdrawn", () => {
  const release = (id, tag_name, draft, prerelease = false) => ({ id, tag_name, draft, prerelease });
  const changes = releaseVisibility([
    release(1, "v1.1.0", true), release(2, "v1.2.0", false), release(3, "v1.3.0", false),
    release(4, "v1.0.2", false), release(5, "v0.98.0", true), release(6, "v1.10.0", true),
    release(7, "v1.2.5", false, true), release(8, "nightly", false),
  ], "v1.3.0");
  assert.deepEqual(changes, [{ id: 1, draft: false }, { id: 4, draft: true }]);
  assert.throws(() => releaseVisibility([], "main"));
});

test("a sample copied from a real PC is told from a made-up one", () => {
  // Invented, and written in parts so this file passes the check it tests.
  const address = ["A1B2", "C3D4", "E5F6"].join(""), home = ["C:\\Users", "somebody", "Desktop"].join("\\");
  assert.deepEqual(privateThings(`"8&1a2b3c4&0&${address}_C00000000"`), ["address of a device"]);
  assert.deepEqual(privateThings(`Dev_${address}`), ["address of a device"]);
  assert.deepEqual(privateThings(address.match(/../g).join(":")), ["address of a device"]);
  assert.deepEqual(privateThings(`let path = "${home}";`), ["folder of a person"]);
  assert.deepEqual(privateThings(["somebody", "mail.test"].join("@")), ["e-mail address"]);
  for (const fine of ["0&001122AABBCC_C00000000", "{0000110b-0000-1000-8000-00805f9b34fb}", "0x6fe69556_704a_47a0_8f24_c28d936fda47",
    "C:/Users/me/Music", "logo@2x.png", "punkable@protonmail.com", "a feedbackdeed of words", "1234567890123 tokens"]) assert.deepEqual(privateThings(fine), [], fine);
});
