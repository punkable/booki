/* The add panel's matching and candidate rules: what shows up, in what order,
 * and what is recognised as already on the dock. */
import test from "node:test";
import assert from "node:assert/strict";
import {
  norm,
  matchScore,
  baseTitle,
  pinnedKeys,
  rank,
} from "../src/dock/app-candidates.js";

test("matching ignores case and accents and prefers prefixes", () => {
  assert.equal(norm("Música"), "musica");
  assert.equal(matchScore("Spotify", "spo"), 3);
  assert.equal(matchScore("Visual Studio Code", "stu"), 2);
  assert.equal(matchScore("Notepad", "pad"), 1);
  assert.equal(matchScore("Notepad", "xyz"), 0);
  assert.equal(matchScore("Anything", ""), 1);
});

test("ranking puts prefix matches first and drops non-matches", () => {
  const list = [{ name: "Steam" }, { name: "Visual Studio" }, { name: "Paint" }, { name: "Obsidian" }];
  assert.deepEqual(rank(list, "st").map((c) => c.name), ["Steam", "Visual Studio"]);
});

test("a file's title leaves its extension out", () => {
  assert.equal(baseTitle("C:\\Start\\Visual Studio Code.lnk"), "Visual Studio Code");
  assert.ok(pinnedKeys([{ kind: "group", children: [{ path: "C:/Start/Spotify.lnk" }] }]).has("c:/start/spotify.lnk"));
});

test('search accepts reordered terms, initials and a single typing error', () => {
  assert.equal(matchScore('Visual Studio Code', 'code visual'), 2);
  assert.equal(matchScore('Visual Studio Code', 'vsc'), 2);
  assert.equal(matchScore('Calculator', 'calclator'), .5);
  assert.equal(matchScore('Spotify', 'spotfiy'), .5);
  assert.equal(matchScore('Calculator', 'ca'), 3);
  assert.equal(matchScore('Calculator', 'zzzz'), 0);
});
