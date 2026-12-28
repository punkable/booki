/* Redacted, local-only publication check. Never print a matched secret. */
import { execFileSync } from "node:child_process";
import { readFileSync, statSync } from "node:fs";
import { pathToFileURL } from "node:url";

/* What a sample copied from a real PC would carry. Samples are made up: these
   names and this address belong to nobody, and nobody can have a ".example"
   (RFC 2606). */
const MADE_UP_USERS = new Set(["me", "a", "owner", "test", "public", "proyectos", "you", "demo", "name", "..."]);
const MADE_UP_ADDRESS = "001122aabbcc";
const OWN_MAIL = /(?:^|@)(?:punkable@protonmail\.com|users\.noreply\.github\.com|anthropic\.com|example\.(?:com|org)|[\w-]+\.example|site\.org)$/i;

/** The kinds of private things a line carries; never the things themselves. */
export function privateThings(line) {
  const found = [];
  // A Bluetooth or network address, bare or with separators. The tail of a
  // GUID looks the same but follows a dash (or, in Rust, four digits and "_").
  for (const [, bare, spaced] of line.matchAll(/(?<![0-9a-f-])(?<![0-9a-f]{4}_)(?:([0-9a-f]{12})|((?:[0-9a-f]{2}[:-]){5}[0-9a-f]{2}))(?![0-9a-f-])/gi)) {
    const address = (bare || spaced).replace(/[:-]/g, "").toLowerCase();
    if (address !== MADE_UP_ADDRESS && (spaced || (/[a-f]/.test(address) && /[0-9]/.test(address)))) found.push("address of a device");
  }
  for (const [, user] of line.matchAll(/\b[a-z]:[\\/]+users[\\/]+([\w.-]+)/gi)) if (!MADE_UP_USERS.has(user.toLowerCase())) found.push("folder of a person");
  for (const [mail] of line.matchAll(/[\w.%+-]+@[\w-]+(?:\.[\w-]+)*\.[a-z]{2,}\b/gi)) if (!OWN_MAIL.test(mail) && !/\.(?:png|jpe?g|svg|js|mjs|css)$/i.test(mail)) found.push("e-mail address");
  return found;
}

function check() {
  const files = [...new Set(execFileSync("git", ["ls-files", "-z", "--cached", "--others", "--exclude-standard"], { encoding: "utf8" }).split("\0").filter(Boolean))];
  const forbiddenPath = /(?:^|\/)(?:test-results|node_modules|\.codex|\.claude|\.cursor|\.agents)(?:\/|$)|^app\/target\/|^docs\/quality\/booki-local-audit-/;
  const credentialFile = /(?:^|\/)(?:\.env(?:\.[^/]+)?|auth\.json|credentials?\.(?:json|toml)|id_(?:rsa|ed25519)|[^/]+\.key)$/i;
  const generated = /(?:^|\/)(?:package-lock\.json|Cargo\.lock)$/;
  const patterns = {
    "private key": /-----BEGIN (?:RSA |EC |OPENSSH |DSA )?PRIVATE KEY-----/,
    "access token": /(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{30,})/,
    "API credential": /\b(?:sk-(?:proj-)?[A-Za-z0-9_-]{40,}|(?:sk|oc|opencode|zen)[-_](?=[A-Za-z]*[0-9])[A-Za-z0-9]{24,}|AIza[A-Za-z0-9_-]{30,}|AKIA[A-Z0-9]{16})\b/,
  };
  const normalized = (text) => text.replaceAll("\\", "/").replace(/\/+/g, "/").toLowerCase();
  const localHomes = [process.env.USERPROFILE, process.env.HOME].filter((home) => home && home.length > 8).map(normalized);
  const findings = [];
  for (const file of files) {
    if (forbiddenPath.test(file) || (credentialFile.test(file) && !file.endsWith(".env.example"))) findings.push(`${file}: excluded local or credential file`);
    if (!/\.(?:js|jsx|mjs|json|md|html|css|rs|toml|yml|yaml|nsh|ps1|py|txt|svg)$/.test(file) || statSync(file).size > 2_000_000) continue;
    const lines = readFileSync(file, "utf8").split(/\r?\n/);
    for (const [index, line] of lines.entries()) {
      if (localHomes.some((home) => normalized(line).includes(home))) findings.push(`${file}:${index + 1}: personal home path (content redacted)`);
      if (!generated.test(file)) for (const name of privateThings(line)) findings.push(`${file}:${index + 1}: ${name} (content redacted)`);
      for (const [name, pattern] of Object.entries(patterns)) if (pattern.test(line)) findings.push(`${file}:${index + 1}: ${name} (content redacted)`);
    }
  }
  if (findings.length) { console.error(findings.join("\n")); process.exitCode = 1; }
  else console.log(`Publication privacy check passed for ${files.length} source files; local data and credentials excluded.`);
}
if (import.meta.url === pathToFileURL(process.argv[1] || "").href) check();
