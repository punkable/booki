/* Builds Booki and its installer: node scripts/package.mjs --target
   x86_64-pc-windows-msvc [--dev] [--sign]. --dev makes Booki Dev, which installs
   beside Booki with its own data. --sign adds the signature every Booki asks
   an update for, with the key in TAURI_SIGNING_PRIVATE_KEY (its name is the one
   of the tool that made it, kept so nobody has to touch the secret).

   For a certificate of Windows it goes in steps, as what is inside has to be
   signed before what wraps it: --parts FOLDER leaves the program and the
   uninstaller to be signed, --from FOLDER makes the installer with them, and
   --seal signs for the updates the installer that is there. */
import { execFileSync } from "node:child_process";
import { copyFileSync, existsSync, mkdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import { opensAnywhere } from "./needs.mjs";

// The installer's maker calls this with the uninstaller it has just made: it is
// taken out to be signed, or the signed one is put in its place.
if (process.argv[2] === "--uninstaller") {
  const made = process.argv[3];
  if (process.env.BOOKI_UNINSTALLER_OUT) copyFileSync(made, process.env.BOOKI_UNINSTALLER_OUT);
  if (process.env.BOOKI_UNINSTALLER_IN) copyFileSync(process.env.BOOKI_UNINSTALLER_IN, made);
  process.exit(0);
}

const option = (name) => process.argv.includes(name);
const target = process.argv[process.argv.indexOf("--target") + 1];
const arch = { "x86_64-pc-windows-msvc": "x64", "aarch64-pc-windows-msvc": "arm64" }[option("--target") ? target : ""];
if (!arch) throw new Error("Expected --target x86_64-pc-windows-msvc or aarch64-pc-windows-msvc.");
const dev = option("--dev");
const [name, id, keys, icons] = dev ? ["Booki Dev", "com.booki.dock.dev", "BookiDev", "icons-dev"] : ["Booki", "com.booki.dock", "Booki", "icons"];
const version = JSON.parse(readFileSync("package.json", "utf8")).version;
const run = (program, args, options = {}) => execFileSync(program, args, { stdio: "inherit", ...options });

const folderOf = (name) => (option(name) ? resolve(process.argv[process.argv.indexOf(name) + 1], arch) : "");
const parts = folderOf("--parts"), from = folderOf("--from");
const folder = resolve("app", "target", target, "release", "bundle", "nsis");
const out = join(folder, `${name}_${version}_${arch}-setup.exe`);

if (!option("--seal")) {
  if (!from) {
    const build = option("--xwin") ? ["xwin", "build"] : ["build"]; // from Linux, to try the installer
    run("cargo", [...build, "--release", "--locked", "--manifest-path", "app/Cargo.toml", "--target", target], { env: { ...process.env, BOOKI_EDITION: dev ? "dev" : "" } });
  }
  const made = join(process.env.CARGO_TARGET_DIR || join("app", "target"), target, "release");
  const program = from ? join(from, "booki-dock.exe") : resolve(made, "booki-dock.exe");
  opensAnywhere(program);
  run(process.execPath, ["scripts/check-binary.mjs", program]);
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });
  const defines = { NAME: name, ID: id, KEYS: keys, VERSION: version, PROGRAM: program, ICONS: resolve("app", icons), OUT: out, SIZE: Math.ceil(statSync(program).size / 1024) + 200 };
  const env = { ...process.env };
  if (parts || from) {
    defines.STEP = `"${process.execPath}" "${resolve("scripts", "package.mjs")}" --uninstaller`;
    if (parts) {
      mkdirSync(parts, { recursive: true });
      copyFileSync(program, join(parts, "booki-dock.exe"));
      env.BOOKI_UNINSTALLER_OUT = join(parts, "uninstall.exe");
    } else env.BOOKI_UNINSTALLER_IN = join(from, "uninstall.exe");
  }
  const usual = ["C:/Program Files (x86)/NSIS/makensis.exe", "C:/Program Files/NSIS/makensis.exe"].find(existsSync);
  run(usual || "makensis", ["-V2", "-WX", ...Object.entries(defines).map(([key, value]) => `-D${key}=${value}`), "booki.nsi"], { cwd: join("app", "installer"), env });
  console.log(`${out}: ${(statSync(out).size / 1024 / 1024).toFixed(1)} MB, the program ${(statSync(program).size / 1024 / 1024).toFixed(1)} MB`);
  if (parts) {
    // That one was only to have the uninstaller: it is not to be given to anybody.
    rmSync(folder, { recursive: true, force: true });
    if (!existsSync(env.BOOKI_UNINSTALLER_OUT)) throw new Error("The uninstaller was not taken out.");
  }
}

if (option("--sign") || option("--seal")) {
  if (!process.env.TAURI_SIGNING_PRIVATE_KEY) throw new Error("TAURI_SIGNING_PRIVATE_KEY is needed to sign.");
  run(process.execPath, [join("node_modules", "@tauri-apps", "cli", "tauri.js"), "signer", "sign", out]);
  if (!existsSync(`${out}.sig`)) throw new Error("The installer was not signed.");
}
