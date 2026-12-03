const js = require('@eslint/js');
const globals = require('globals');
const prettier = require('eslint-config-prettier');

// Formatting is Prettier's job (npm run format); ESLint only checks correctness.
module.exports = [
  { ignores: ['node_modules/', 'dist/', 'out/', 'graft/'] },
  js.configs.recommended,
  {
    rules: {
      'no-unused-vars': ['warn', { argsIgnorePattern: '^_' }],
      'prefer-const': 'error',
      'no-var': 'error',
      eqeqeq: ['warn', 'smart'],
      'no-implied-eval': 'error',
      'no-new-func': 'error'
    }
  },
  {
    // Electron main process and Node scripts: CommonJS.
    files: [
      'main.js',
      'preload.js',
      'scripts/**/*.js',
      'eslint.config.js',
      'src/utils/security.js' // required by main.js, not the renderer
    ],
    languageOptions: {
      sourceType: 'commonjs',
      globals: globals.node
    }
  },
  {
    // Renderer: ES modules in the browser, plus libraries loaded by index.html.
    files: ['src/**/*.js'],
    ignores: ['src/utils/security.js'],
    languageOptions: {
      sourceType: 'module',
      globals: {
        ...globals.browser,
        feather: 'readonly',
        Notyf: 'readonly',
        ExifReader: 'readonly'
      }
    }
  },
  prettier
];
