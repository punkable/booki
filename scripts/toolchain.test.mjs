/* Everything is checked and built with the same Rust: a workflow that took
 * another would stop at rules that nobody saw before pushing.
 */
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, readdirSync } from "node:fs";

const root = new URL("../", import.meta.url);
const read = (name) => readFileSync(new URL(name, root), "utf8");

test("the workflows use the Rust of rust-toolchain.toml", () => {
  const [, ours] = read("rust-toolchain.toml").match(/^channel = "(\d+\.\d+\.\d+)"$/m);
  const flows = readdirSync(new URL(".github/workflows/", root)).map((name) => [name, read(`.github/workflows/${name}`)]);
  const named = flows.flatMap(([name, text]) => [...text.matchAll(/^\s+toolchain: "?([^"\n]+)"?$/gm)].map((one) => [name, one[1]]));
  const used = flows.flatMap(([, text]) => [...text.matchAll(/rust-toolchain@/g)]);
  assert.equal(named.length, used.length);
  assert.deepEqual(named.filter(([, version]) => version !== ours), []);
});
