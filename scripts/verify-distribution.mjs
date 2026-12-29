// Validate the entire public file set before uploading or publishing a draft.
import { createHash } from "node:crypto";
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { checkBinary } from "./check-binary.mjs";
import { verifyUpdate } from "./verify-update.mjs";

const [, , kind, folder, version] = process.argv;
if (!["booki", "media"].includes(kind) || !folder || !/^\d+\.\d+\.\d+$/.test(version)) {
  throw Error("Expected booki or media, asset directory and version");
}
const expected = new Set();
const read = name => {
  expected.add(name);
  return readFileSync(join(folder, name));
};
const signed = name => {
  const data = read(name);
  const sig = read(name + ".sig").toString("utf8").trim();
  verifyUpdate(data, sig, name);
  return { data, sig };
};
const feed = kind === "booki" && JSON.parse(read("latest.json"));
for (const [arch, platform] of [["x64", "windows-x86_64"], ["arm64", "windows-aarch64"]]) {
  if (kind === "booki") {
    const name = "Booki_" + version + "_" + arch + "-setup.exe";
    const { data, sig } = signed(name);
    checkBinary(data);
    const entry = feed.platforms[platform];
    if (feed.version !== version || entry.size !== data.length || entry.signature !== sig ||
        entry.url !== "https://github.com/punkable/booki/releases/download/v" + version + "/" + name) {
      throw Error("Unexpected updater entry for " + arch);
    }
  } else {
    for (const product of ["booki-pulso", "booki-estudio"]) {
      const stem = product + "-windows-" + arch;
      const { data } = signed(stem + "-v1.json");
      const m = JSON.parse(data);
      const exe = read(stem + ".exe");
      checkBinary(exe);
      const pe = exe.readUInt32LE(60);
      if (exe.readUInt16LE() !== 0x5a4d || exe.readUInt32LE(pe) !== 0x4550 ||
          exe.readUInt16LE(pe + 4) !== (arch === "x64" ? 0x8664 : 0xaa64) ||
          m.product !== product || m.version !== version || m.arch !== arch ||
          m.protocol !== 1 || m.min_booki !== "3.0.0" || m.size !== exe.length ||
          m.size > 32 * 1024 * 1024 || m.sha256 !== createHash("sha256").update(exe).digest("hex")) {
        throw Error("Unexpected signed media package " + stem);
      }
    }
  }
}
const entries = readdirSync(folder, { withFileTypes: true });
if (entries.length !== expected.size || entries.some(e => !e.isFile() || !expected.has(e.name))) {
  throw Error("Unexpected files in release directory");
}
console.log("Verified", expected.size, "public assets for", kind, version);
