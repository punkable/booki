// JS equivalent for the ASCII executable corpus in desktop.rs.
import console from "node:console";
import assert from "node:assert/strict";
import { performance } from "node:perf_hooks";
const paths = ["C:/apps/ChatGPT.exe", "C:/apps/CLAUDE.exe", "C:/apps/chrome.exe", "C:/apps/Hermes Agent.exe",
  "opencode-rust.exe", "C:/apps/notepad.exe", "C:/apps/Code.exe", "C:/apps/Explorer.exe"];
const providers = new Map([
  ["chatgpt.exe", "chatgpt"], ["claude.exe", "claude-app"], ["codex.exe", "codex"],
  ["opencode.exe", "opencode"], ["opencode desktop.exe", "opencode"], ["opencode-rust.exe", "opencode"],
  ["hermes.exe", "hermes"], ["hermes agent.exe", "hermes"], ["hermes-agent.exe", "hermes"],
  ["cursor.exe", "cursor"], ["windsurf.exe", "windsurf"],
]);
function provider(path) {
  const start = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\")) + 1;
  return providers.get(path.slice(start).toLowerCase());
}
const samples = [];
const passes = 100000;
for (let round = 0; round < 12; round++) {
  let sum = 0;
  const start = performance.now();
  for (let i = 0; i < passes; i++) for (const path of paths) if (provider(path)) sum++;
  const elapsed = (performance.now() - start) * 1e6 / (passes * paths.length);
  assert.equal(sum, passes * 4);
  if (round) samples.push(elapsed);
}
console.log("JS desktop provider", samples.sort((a,b) => a - b)[5].toFixed(1), "ns/input (median of 11)");
