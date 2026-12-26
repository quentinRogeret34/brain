import { signal } from "../core/signal.js";
import { state } from "../core/state.js";
import { redrawBlocks } from "../note/editor.js";
import { loadScript } from "./vendor.js";

const mermaidCache = new Map();
let mermaidSequence = 0;

export const cssVar = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();
export const isDark = () => getComputedStyle(document.documentElement).colorScheme.includes("dark");

const loadMermaid = () => window.BrainMermaid ?? loadScript("vendor/mermaid.js", "Mermaid", initMermaid);

function initMermaid() {
  BrainMermaid.mermaid.initialize({
    startOnLoad: false,
    securityLevel: "strict",
    theme: "base",
    htmlLabels: false,
    fontFamily: "Inter, -apple-system, sans-serif",
    flowchart: { htmlLabels: false, curve: "basis" },
    themeVariables: {
      darkMode: isDark(),
      fontFamily: "Inter, -apple-system, sans-serif",
      fontSize: "14px",
      background: cssVar("--surface"),
      primaryColor: cssVar("--accent-soft"),
      primaryTextColor: cssVar("--text"),
      primaryBorderColor: cssVar("--accent"),
      secondaryColor: cssVar("--surface-sunken"),
      tertiaryColor: cssVar("--chip-bg"),
      lineColor: cssVar("--text-secondary"),
      textColor: cssVar("--text"),
      mainBkg: cssVar("--accent-soft"),
      nodeBorder: cssVar("--accent"),
      clusterBkg: cssVar("--surface-sunken"),
      clusterBorder: cssVar("--border-strong"),
      noteBkgColor: cssVar("--warning-soft"),
      noteBorderColor: cssVar("--warning"),
      noteTextColor: cssVar("--text"),
      edgeLabelBackground: cssVar("--surface"),
      actorBkg: cssVar("--accent-soft"),
      actorBorder: cssVar("--accent"),
      actorTextColor: cssVar("--text"),
      signalColor: cssVar("--text-secondary"),
      signalTextColor: cssVar("--text"),
    },
  });
  mermaidCache.clear();
}

const themed = signal();

/** After the diagrams took the colours of a new theme. */
export const onDiagramTheme = themed.on;

export function applyDiagramTheme() {
  if (window.BrainMermaid) initMermaid();
  redrawBlocks();
  themed.emit();
}

export async function renderMermaid(code) {
  await loadMermaid();
  if (!mermaidCache.has(code)) {
    const id = `mmd-${++mermaidSequence}`;
    const promise = BrainMermaid.mermaid.render(id, code).then(
      (result) => result.svg,
      (error) => {
        document.getElementById(`d${id}`)?.remove();
        mermaidCache.delete(code);
        throw error;
      },
    );
    mermaidCache.set(code, promise);
  }
  return mermaidCache.get(code);
}

export const mermaidMessage = (error) => String(error?.message ?? error).split("\n").slice(0, 6).join("\n");

export function bindDiagramTheme() {
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => {
    if (state.theme === "system") applyDiagramTheme();
  });
}
