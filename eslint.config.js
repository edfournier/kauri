import js from "@eslint/js";
import globals from "globals";
import reactHooks from "eslint-plugin-react-hooks";
import { reactRefresh } from "eslint-plugin-react-refresh";
import { defineConfig } from "eslint/config";
import tseslint from "typescript-eslint";

const tsFiles = ["src/**/*.{ts,tsx}", "vite.config.ts"];
const tsParserOptions = {
    projectService: true,
    tsconfigRootDir: import.meta.dirname,
};

export default defineConfig(
    {
        ignores: ["dist/**", "src-tauri/target/**", "node_modules/**"],
    },
    {
        files: tsFiles,
        extends: [js.configs.recommended, tseslint.configs.recommendedTypeChecked],
        languageOptions: {
            parserOptions: tsParserOptions,
        },
    },
    {
        files: ["src/**/*.{ts,tsx}"],
        extends: [reactHooks.configs.flat.recommended, reactRefresh.configs.vite()],
        languageOptions: {
            globals: globals.browser,
        },
        rules: {
            curly: ["error", "all"],
            "@typescript-eslint/consistent-type-imports": "error",
        },
    },
    {
        files: ["vite.config.ts"],
        languageOptions: {
            globals: globals.node,
        },
    },
    {
        files: ["src/contexts/ServiceContext.tsx"],
        rules: {
            "react-refresh/only-export-components": "off",
        },
    },
    {
        files: ["eslint.config.js"],
        extends: [js.configs.recommended],
        languageOptions: {
            globals: globals.node,
        },
    },
);
