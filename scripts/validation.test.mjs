import { test } from "node:test";
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { privateThings } from "./check-publication.mjs";
import { lacks } from "./needs.mjs";
import { releaseVisibility } from "./release-visibility.mjs";

const script = join(dirname(fileURLToPath(import.meta.url)), "prepare-release.mjs");
function fixture() {
  const dir = mkdtempSync(join(tmpdir(), "booki-release-validation-"));
  const version = "1.2.3";
  writeFileSync(join(dir, "package.json"), JSON.stringify({ version }));
  for (const [target, arch] of [["x86_64-pc-windows-msvc", "x64"], ["aarch64-pc-windows-msvc", "arm64"]]) {
    const nsis = join(dir, "app", "target", target, "release", "bundle", "nsis");
    mkdirSync(nsis, { recursive: true });
    writeFileSync(join(nsis, `Booki_${version}_${arch}-setup.exe`), arch);
    writeFileSync(join(nsis, `Booki_${version}_${arch}-setup.exe.sig`), `signature-${arch}`);
  }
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
    assert.ok(manifest.platforms["windows-x86_64"].size > 0);
    // What it brings, by language; and one that does not say it is not prepared.
    const news = (gains) => {
      mkdirSync(join(dir, "app", "src", "bar"), { recursive: true });
      const one = { version: "1.2.3", headline: "H", gains, sections: [["refresh", "Part", ["A note"]]] };
      writeFileSync(join(dir, "app", "src", "bar", "news.json"), JSON.stringify({ en: [one], es: [one] }));
    };
    news([["Clear", "It is told"]]);
    execFileSync(process.execPath, [script], { cwd: dir });
    const told = JSON.parse(readFileSync(join(dir, "dist", "release-assets", "latest.json"), "utf8")).news;
    assert.deepEqual(told.es, { headline: "H", gains: [["Clear", "It is told"]], sections: [["Part", ["A note"]]] });
    news([]);
    assert.throws(() => execFileSync(process.execPath, [script], { cwd: dir, stdio: "pipe" }), /does not say/);
  } finally { cleanup(dir); }
});
test("missing updater signature blocks release preparation", () => {
  const { dir, version } = fixture();
  try {
    rmSync(join(dir, "app", "target", "aarch64-pc-windows-msvc", "release", "bundle", "nsis", `Booki_${version}_arm64-setup.exe.sig`));
    assert.throws(() => execFileSync(process.execPath, [script], { cwd: dir, stdio: "pipe" }), /Missing/);
  } finally { cleanup(dir); }
});

test("bundle validation asks for the installer and refuses one of another edition", () => {
  const { dir, version } = fixture();
  try {
    const validator = join(dirname(script), "check-bundles.mjs");
    const check = () => execFileSync(process.execPath, [validator, "x64"], { cwd: dir, stdio: "pipe" });
    check();
    const folder = join(dir, "app", "target", "x86_64-pc-windows-msvc", "release", "bundle", "nsis");
    writeFileSync(join(folder, `Booki Dev_${version}_x64-setup.exe`), "another edition");
    assert.throws(check, /Mixed or stale/);
    rmSync(join(folder, `Booki_${version}_x64-setup.exe`));
    assert.throws(check, /Missing x64/);
  } finally { cleanup(dir); }
});

test("a program that a new Windows cannot open is not packed", () => {
  const program = (...names) => Buffer.from(["MZ", "kernel32.dll", ...names, "\u00ff"].join("\0"), "latin1");
  assert.deepEqual(lacks(program("VCRUNTIME140.dll", "vcruntime140_1.dll", "VCRUNTIME140.dll")), ["vcruntime140.dll", "vcruntime140_1.dll"]);
  assert.deepEqual(lacks(program("MSVCP140.dll")), ["msvcp140.dll"]);
  assert.deepEqual(lacks(program("ntdll.dll", "api-ms-win-core-synch-l1-2-0.dll")), []);
  assert.match(readFileSync(new URL("../.cargo/config.toml", import.meta.url), "utf8"), /\+crt-static/);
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
  assert.deepEqual(privateThings(["somebody", "shop.example.net"].join("@")), ["e-mail address"]);
  for (const fine of ["0&001122AABBCC_C00000000", "{0000110b-0000-1000-8000-00805f9b34fb}", "0x6fe69556_704a_47a0_8f24_c28d936fda47",
    "C:/Users/me/Music", "logo@2x.png", "punkable@protonmail.com", "news@shop.example", "a feedbackdeed of words", "1234567890123 tokens"]) assert.deepEqual(privateThings(fine), [], fine);
});

test("session references are reported without echoing their identifiers", () => {
  for (const text of ["Claude" + "-Session: demo", "https://claude.ai/" + "code/session_demo", "https://chatgpt.com/" + "c/demo"]) {
    assert.deepEqual(privateThings(text), ["private session reference"]);
  }
});

import { checkBinary } from "./check-binary.mjs";
test("binary checks reject embedded tokens, private paths and sessions without echoing values", () => {
  for (const encoding of ["utf8", "utf16le"]) {
    for (const sample of ["sk-" + "z".repeat(48), "ghp_" + "a".repeat(39),
      "C:" + "/Users/" + "placeholder/Documents", "https://claude" + ".ai/code/" + "example"]) {
      const data = Buffer.concat([Buffer.from([0]), Buffer.from(sample, encoding)]);
      assert.throws(() => checkBinary(data), { message: "Private material in binary. Match withheld." });
    }
  }
  assert.doesNotThrow(() => checkBinary(Buffer.from("task-" + "field".repeat(12))));
});
