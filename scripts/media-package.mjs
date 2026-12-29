// Prepare per-architecture manifests in an isolated job, without loading the binaries.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { execFileSync } from "node:child_process";

const [, , dir, version, arch, mode] = process.argv;
if (!dir || !/^(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})\.(0|[1-9]\d{0,8})$/.test(version) || !["x64", "arm64"].includes(arch) || !["--sign", "--preview"].includes(mode)) throw Error("Expected directory, version, architecture and mode");
if (mode === "--sign" && !process.env.TAURI_SIGNING_PRIVATE_KEY) throw Error("Signing key required");
for (const product of ["booki-pulso", "booki-estudio"]) {
  const stem = join(dir, product + "-windows-" + arch);
  const data = readFileSync(join(dir, product + ".exe"));
  const pe = data.readUInt32LE(60);
  if (data.length > 32 * 1024 * 1024 || data.readUInt16LE(0) !== 0x5a4d || data.readUInt32LE(pe) !== 0x4550 || data.readUInt16LE(pe + 4) !== (arch === "x64" ? 0x8664 : 0xaa64)) throw Error("Unexpected executable format");
  const sha256 = createHash("sha256").update(data).digest("hex");
  const manifest = { product, protocol: 1, arch, version, min_booki: "3.0.0", sha256, size: data.length };
  const path = stem + "-v1.json";
  writeFileSync(stem + ".exe", data, { flag: "wx" });
  writeFileSync(path, JSON.stringify(manifest) + "\n", { flag: "wx" });
  if (mode === "--sign") execFileSync(process.execPath, ["node_modules/@tauri-apps/cli/tauri.js", "signer", "sign", path], { stdio: "inherit" });
}
