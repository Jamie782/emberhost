import js from "@eslint/js";
import hooks from "eslint-plugin-react-hooks";
import globals from "globals";
import ts from "typescript-eslint";

export default ts.config(js.configs.recommended, ...ts.configs.recommended, hooks.configs.flat["recommended-latest"], {
  languageOptions: { globals: globals.browser },
  rules: { "@typescript-eslint/no-unused-vars": ["error", { argsIgnorePattern: "^_" }], "react-hooks/set-state-in-effect": "off", "react-hooks/incompatible-library": "off" },
});
