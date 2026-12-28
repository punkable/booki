/* What a program looks for when it opens and a new Windows does not have: the
   library of Visual C++, that comes with other programs and not with Windows. */
import { readFileSync } from "node:fs";

export const lacks = (program) => {
  const found = program.toString("latin1").match(/\b(?:vcruntime|msvcp|concrt|vcomp)\d[\w-]*\.dll/gi) || [];
  return [...new Set(found.map((name) => name.toLowerCase()))];
};

export function opensAnywhere(path) {
  const all = lacks(readFileSync(path));
  if (all.length) throw new Error(`${path} would not open on a new Windows: it needs ${all.join(", ")} (.cargo/config.toml).`);
}
