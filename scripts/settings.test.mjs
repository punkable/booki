/* A switch in Settings that nothing obeys looks like any other and does
 * nothing: "Show names on hover" was one. Every setting is read somewhere
 * besides where it is shown, kept and carried to another PC.
 */
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";

const root = new URL("../app/src/", import.meta.url);
const read = (name) => readFileSync(new URL(name, root), "utf8").split("#[cfg(test)]\nmod tests")[0];
// Of Settings themselves, or of the file they are kept in.
const own = ["ignored_app_suggestions", "settings_intro_seen", "settings_rev"];

test("every setting does something", () => {
  const files = readdirSync(root, { recursive: true }).filter((name) => name.endsWith(".rs"));
  const apart = /^(config|carry)|prefs|assistant.plan/;
  const code = files.filter((name) => !apart.test(name)).map(read).join("\n");
  const config = read("config.rs");
  const from = config.indexOf("pub struct Config");
  const fields = [...config.slice(from, config.indexOf("\n}\n", from)).matchAll(/^ {4}pub (\w+):/gm)].map((one) => one[1]);
  assert.ok(fields.length > 60, `only ${fields.length} settings were found`);
  const idle = fields.filter((name) => !own.includes(name) && !new RegExp(`\\.${name}\\b`).test(code));
  assert.deepEqual(idle, []);
});

test("every gesture that can be turned off is asked about before it is done", () => {
  const files = readdirSync(root, { recursive: true }).filter((name) => name.endsWith(".rs"));
  const code = files.map(read).join("\n");
  const all = read("gestures.rs").match(/GESTURES[^;]*; \d+\] = \[([^\]]*)\]/)[1];
  const names = [...all.matchAll(/"(\w+)"/g)].map((one) => one[1]);
  assert.ok(names.length > 4);
  assert.deepEqual(names.filter((name) => !code.includes(`takes("${name}")`)), []);
});
