import js from '@eslint/js'
import vue from 'eslint-plugin-vue'
import tseslint from 'typescript-eslint'

export default tseslint.config(
  { ignores: ['dist/**', 'src-tauri/target/**', 'src-tauri/gen/**'] },
  { files: ["scripts/browser-smoke.mjs"], languageOptions: { globals: { document: "readonly", getComputedStyle: "readonly" } } },
  { files: ["scripts/android-smoke.mjs"], languageOptions: { globals: { fetch: "readonly", WebSocket: "readonly" } } },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  ...vue.configs['flat/essential'],
  {
    files: ['**/*.vue'],
    rules: { "no-undef": "off" },
    languageOptions: { parserOptions: { parser: tseslint.parser } },
  },
)
