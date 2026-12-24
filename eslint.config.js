/* Lint for what builds Booki: the texts and drawings in data/ and the tools in
   scripts/. Booki itself is Rust (clippy). Deliberately narrow: it catches
   mistakes, not style, so a rule that fires always means something is wrong. */
import js from "@eslint/js";
import globals from "globals";

export default [
  { ignores: ["dist/**", "**/node_modules/**", "src-tauri/**", ".claude/**"] },
  js.configs.recommended,
  {
    files: ["data/**/*.js", "scripts/**/*.mjs", "tools/**/*.mjs", "*.config.js"],
    languageOptions: { ecmaVersion: 2022, sourceType: "module", globals: { ...globals.node } },
    rules: {
      "no-empty": ["error", { allowEmptyCatch: true }],
      "no-unused-vars": ["error", { args: "after-used", argsIgnorePattern: "^_", varsIgnorePattern: "^_", caughtErrors: "all", caughtErrorsIgnorePattern: "^_" }],
    },
  },
];
