// Prepare, publish or independently audit a public prerelease of both add-ons.
// All uploads originate in the signed, verified directory, never a local profile.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readdirSync, readFileSync, mkdirSync } from "node:fs";
import { join, resolve } from "node:path";

const [, , action, source, version, commit] = process.argv;
if (!["draft", "publish", "audit"].includes(action) || !source ||
    !/^0\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/.test(version) || !/^[0-9a-f]{40}$/.test(commit)) {
  throw Error("Expected draft, publish or audit, signed directory, 0.x version and reviewed commit");
}
const repo = "punkable/booki-pulso";
const tag = "v" + version;
const run = (command, ...args) => execFileSync(command, args, { encoding: "utf8" }).trim();
const gh = (...args) => run("gh", "release", ...args, "--repo", repo);
const api = path => run("gh", "api", "repos/" + repo + "/" + path, "--jq", ".sha");
const verify = dir => run(process.execPath, "scripts/verify-distribution.mjs", "media", dir, version);
const digest = (dir, file) => createHash("sha256").update(readFileSync(join(dir, file))).digest("hex");
const dir = resolve(source);
verify(dir);
const files = readdirSync(dir);
const notesPath = "docs/" + version + ".md";
const worker = resolve("../booki-pulso");
const notes = join(worker, notesPath);
const git = (...args) => run("git", "-C", worker, ...args);
const title = "Pulso y Estudio " + version + " · Alfa";
const confirmation = () => {
  if (git("rev-parse", "HEAD") !== commit || git("status", "--porcelain") ||
      api("commits/main") !== commit) throw Error("Review the component source and main before publishing");
  execFileSync("python", ["tests/publication.py"], { cwd: worker, stdio: "inherit" });
};
if (action !== "audit") confirmation();
if (action === "draft") {
  if (git("ls-remote", "origin", "refs/tags/" + tag)) throw Error("Tag already exists");
  gh("create", tag, "--target", commit, "--draft", "--prerelease", "--title", title, "--notes-file", notes);
  gh("upload", tag, ...files.map(f => join(dir, f)));
}
function compare(publicRelease) {
  const state = JSON.parse(gh("view", tag, "--json", "isPrerelease,isDraft,targetCommitish,assets,body,name"));
  if (!state.isPrerelease || state.isDraft === publicRelease || state.assets.length !== files.length ||
      state.targetCommitish !== commit || state.name !== title ||
      state.body.replaceAll("\r\n","\n").trim() !== git("show", commit + ":" + notesPath)) {
    throw Error("Unexpected release contents or source");
  }
  const checks = resolve("dist", "media-audit");
  mkdirSync(checks, { recursive: true });
  const downloaded = mkdtempSync(join(checks, "check-"));
  if (!publicRelease && git("ls-remote", "origin", "refs/tags/" + tag)) throw Error("Tag already exists");
  if (publicRelease) {
    if (api("commits/" + tag) !== commit) throw Error("Release tag changed");
    for (const name of files) {
      run("curl", "-q", "-fsSL", "--retry", "3", "--proto", "=https", "-o", join(downloaded, name),
        "https://github.com/" + repo + "/releases/download/" + tag + "/" + name);
    }
  } else {
    gh("download", tag, "--dir", downloaded);
  }
  verify(downloaded);
  for (const name of files) {
    if (!state.assets.some(asset => asset.name === name) || digest(dir, name) !== digest(downloaded, name)) {
      throw Error("Release differs from the verified package");
    }
  }
}
if (action !== "audit") compare(false);
if (action === "publish") {
  confirmation();
  gh("edit", tag, "--draft=false", "--prerelease");
}
if (action !== "draft") compare(true);
console.log(tag, action, "verified");
