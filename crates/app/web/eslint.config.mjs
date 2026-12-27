const browser =
  "window document localStorage navigator location setTimeout clearTimeout setInterval clearInterval requestAnimationFrame matchMedia getComputedStyle " +
  "crypto performance ResizeObserver IntersectionObserver Event CustomEvent Node Image Blob File FileReader atob URL TextEncoder DOMParser XMLSerializer";

export default [
  {
    files: ["ui/js/**/*.js"],
    languageOptions: {
      globals: Object.fromEntries(`${browser} BrainEditor BrainMermaid BrainExcalidraw`.split(" ").map((name) => [name, "readonly"])),
    },
    rules: {
      "no-undef": "error",
      "no-unused-vars": ["error", { args: "none" }],
      "no-redeclare": "error",
      "no-dupe-keys": "error",
      "no-unreachable": "error",
      "no-self-assign": "error",
      "no-import-assign": "error",
      "no-const-assign": "error",
      "no-restricted-syntax": [
        "error",
        { selector: "MemberExpression[object.name='window'][property.name=/^Brain(?!Mermaid|Excalidraw)/]", message: "Import the module instead of going through window." },
      ],
    },
  },
];
