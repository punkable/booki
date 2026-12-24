/* Builds Booki and its installer: node scripts/package.mjs --target
   x86_64-pc-windows-msvc [--dev] [--sign]. --dev makes Booki Dev, which installs
   beside Booki with its own data. --sign adds the signature every Booki asks
   an update for, with the key in TAURI_SIGNING_PRIVATE_KEY (its name is the one
   of the tool that made it, kept so nobody has to touch the secret). */
import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { join, resolve } from "node:path";

const option = (name) => process.argv.includes(name);
const target = process.argv[process.argv.indexOf("--target") + 1];
const arch = { "x86_64-pc-windows-msvc": "x64", "aarch64-pc-windows-msvc": "arm64" }[option("--target") ? target : ""];
if (!arch) throw new Error("Expected --target x86_64-pc-windows-msvc or aarch64-pc-windows-msvc.");
const dev = option("--dev");
const [name, id, keys, icons] = dev ? ["Booki Dev", "com.booki.dock.dev", "BookiDev", "icons-dev"] : ["Booki", "com.booki.dock", "Booki", "icons"];
const version = JSON.parse(readFileSync("package.json", "utf8")).version;
const run = (program, args, options = {}) => execFileSync(program, args, { stdio: "inherit", ...options });

const build = option("--xwin") ? ["xwin", "build"] : ["build"]; // from Linux, to try the installer
run("cargo", [...build, "--release", "--locked", "--manifest-path", "src-tauri/Cargo.toml", "--target", target], { env: { ...process.env, BOOKI_EDITION: dev ? "dev" : "" } });

const made = join(process.env.CARGO_TARGET_DIR || join("src-tauri", "target"), target, "release");
const program = resolve(made, "booki-dock.exe");
const folder = resolve("src-tauri", "target", target, "release", "bundle", "nsis");
rmSync(folder, { recursive: true, force: true });
mkdirSync(folder, { recursive: true });
const out = join(folder, `${name}_${version}_${arch}-setup.exe`);
const defines = { NAME: name, ID: id, KEYS: keys, VERSION: version, PROGRAM: program, ICONS: resolve("src-tauri", icons), OUT: out, SIZE: Math.ceil(statSync(program).size / 1024) + 200 };
const usual = ["C:/Program Files (x86)/NSIS/makensis.exe", "C:/Program Files/NSIS/makensis.exe"].find(existsSync);
run(usual || "makensis", ["-V2", "-WX", ...Object.entries(defines).map(([key, value]) => `-D${key}=${value}`), "booki.nsi"], { cwd: join("src-tauri", "installer") });

if (option("--sign")) {
  if (!process.env.TAURI_SIGNING_PRIVATE_KEY) throw new Error("TAURI_SIGNING_PRIVATE_KEY is needed to sign.");
  run(process.execPath, [join("node_modules", "@tauri-apps", "cli", "tauri.js"), "signer", "sign", out]);
  if (!existsSync(`${out}.sig`)) throw new Error("The installer was not signed.");
}
console.log(`${out}: ${(statSync(out).size / 1024 / 1024).toFixed(1)} MB, the program ${(statSync(program).size / 1024 / 1024).toFixed(1)} MB`);
