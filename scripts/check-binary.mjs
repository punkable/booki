// Only report the class of finding. Do not echo strings from a binary into CI.
import { readFileSync } from "node:fs";
import { basename } from "node:path";
import { pathToFileURL } from "node:url";

export function checkBinary(data, dock = false) {
  const raw = data.toString("latin1");
  // Decode only printable UTF-16LE runs, including strings at odd offsets.
  // eslint-disable-next-line no-control-regex
  const wide = raw.match(/(?:[ -~]\x00){12,}/g) ?? [];
  for (let text of [raw, wide.join("\n").replaceAll("\0", "")]) {
    // The clipboard classifier includes these adjacent prefixes as literals.
    if (dock) text = text.replace(/sk-(?:oc_sk_)?ghp_gho_github_pat_xoxb-xoxp-akiapasswordpasswdpwd/g, "");
    const privateData = [
      /-----BEGIN (?:RSA |EC |OPENSSH |DSA )?PRIVATE KEY-----/,
      /(?:gh[pousr]_|github_pat_|AIza|\bsk-(?:proj-)?|opencode[-_])[A-Za-z0-9_-]{30,}|AKIA[A-Z0-9]{16}/,
      /(?:chatgpt[.]com\/(?:c|share|codex\/tasks)|claude[.]ai\/(?:code|chat|share))\/[\w-]+|(?:claude|codex)-session\s*:/i,
      /[a-z]:[\\/]+users[\\/]+(?!(?:runneradmin|runner|public)[\\/])[\w.-]+[\\/]|\/(?:home|Users)\/[\w.-]+\//i,
    ];
    if (privateData.some(pattern => pattern.test(text))) throw Error("Private material in binary. Match withheld.");
  }
}
if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const files = process.argv.slice(2);
  if (!files.length) throw Error("Binary path required");
  for (const file of files) checkBinary(readFileSync(file), basename(file) === "booki-dock.exe");
  console.log("Binary publication checks passed");
}
