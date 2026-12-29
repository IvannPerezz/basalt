import js from '@eslint/js'
import vue from 'eslint-plugin-vue'
import globals from 'globals'
import ts from 'typescript-eslint'

export default ts.config(
  { ignores: ['dist', 'src-tauri', 'src/ipc/bindings.ts'] },
  js.configs.recommended,
  ts.configs.strict,
  vue.configs['flat/recommended-error'],
  {
    languageOptions: { globals: globals.browser },
  },
  {
    files: ['**/*.vue'],
    languageOptions: { parserOptions: { parser: ts.parser } },
    rules: {
      // TypeScript already reports undefined names.
      'no-undef': 'off',
      // An optional prop is `undefined`, and its type says so.
      'vue/require-default-prop': 'off',
      'vue/max-attributes-per-line': 'off',
      'vue/singleline-html-element-content-newline': 'off',
      // Remote content must go through a sanitizer component instead.
      'vue/no-v-html': 'error',
    },
  },
)
