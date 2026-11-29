import svelte from "eslint-plugin-svelte";
import tseslint from "typescript-eslint";

export default tseslint.config(
  ...tseslint.configs.recommended,
  ...svelte.configs["flat/recommended"],
  {
    ignores: [".svelte-kit/**", "build/**", "node_modules/**", "src-tauri/**"],
  },
  {
    files: ["**/*.svelte"],
    languageOptions: {
      parserOptions: {
        parser: tseslint.parser,
      },
    },
  },
);
