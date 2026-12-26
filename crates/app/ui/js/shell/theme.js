import { call } from "../core/backend.js";
import { $, autosize, el, icon } from "../core/dom.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { applyDiagramTheme, cssVar } from "../diagrams/mermaid.js";
import { paintTheme } from "./custom-theme.js";

let saved = { id: "system", colors: null };

const THEMES = [
  { id: "system", label: "Système", colors: ["#efede9", "#fffefc", "#2c6a61"] },
  { id: "papier", label: "Papier", colors: ["#ebe4d6", "#fbf7ee", "#8a4b2a"] },
  { id: "graphite", label: "Graphite", colors: ["#e9ebee", "#ffffff", "#2f4a6d"] },
  { id: "nuit", label: "Nuit", colors: ["#131416", "#1b1c1f", "#8fb3e3"] },
  { id: "custom", label: "Personnalisé" },
];

function applyTheme(id) {
  state.theme = id;
  // The first custom theme starts from the colours on screen.
  if (id === "custom") state.themeColors ??= { surface: cssVar("--surface"), accent: cssVar("--accent") };
  paintTheme(id, state.themeColors);
  renderThemePicker();
  applyDiagramTheme();
}

export function restoreTheme(id, colors) {
  saved = { id, colors };
  state.themeColors = colors;
  applyTheme(id);
}

const isThemeSaved = () => state.theme === saved.id && state.themeColors === saved.colors;

export function revertTheme() {
  if (!isThemeSaved()) restoreTheme(saved.id, saved.colors);
}

export async function saveTheme() {
  if (isThemeSaved()) return;
  saved = { id: state.theme, colors: state.themeColors };
  await call("set_pref", { key: "theme", value: saved.id });
  if (saved.colors) await call("set_pref", { key: "theme_colors", value: JSON.stringify(saved.colors) });
}

export function cycleTheme() {
  const themes = THEMES.filter(({ id }) => id !== "custom" || state.themeColors);
  const index = themes.findIndex((t) => t.id === state.theme);
  const next = themes[(index + 1) % themes.length];
  applyTheme(next.id);
  saveTheme();
  toast(`Thème : ${next.label}`);
}

function themeSwatch({ id, colors }) {
  const shown = id === "custom" ? state.themeColors && [state.themeColors.surface, state.themeColors.accent] : colors;
  return el("span", { class: "theme-swatch" }, ...(shown ? shown.map((c) => el("span", { style: `background:${c}` })) : [icon("palette")]));
}

export function renderThemePicker() {
  $("#theme-picker").replaceChildren(
    ...THEMES.map((theme) =>
      el(
        "button",
        {
          type: "button",
          role: "radio",
          "aria-checked": String(theme.id === state.theme),
          class: theme.id === state.theme ? "theme-option is-active" : "theme-option",
          onclick: () => applyTheme(theme.id),
        },
        themeSwatch(theme),
        theme.label,
      ),
    ),
  );
  $("#theme-colors").hidden = state.theme !== "custom";
  if (state.themeColors) {
    $("#theme-surface").value = state.themeColors.surface;
    $("#theme-accent").value = state.themeColors.accent;
  }
}

function pickThemeColors() {
  state.themeColors = { surface: $("#theme-surface").value, accent: $("#theme-accent").value };
  paintTheme("custom", state.themeColors);
  renderThemePicker();
}

/** From 0, the reading width, to 100, the whole panel. */
export function applyPageWidth(percent) {
  state.pageWidth = percent;
  document.documentElement.style.setProperty("--page-stretch", percent / 100);
  if (state.view === "note") autosize($("#title"));
}

export function pageWidthSlider() {
  const slider = el("input", { type: "range", class: "range", min: 0, max: 100, step: 5, value: state.pageWidth, "aria-label": "Largeur des pages" });
  slider.addEventListener("input", () => applyPageWidth(Number(slider.value)));
  slider.addEventListener("change", () => call("set_pref", { key: "page_width", value: slider.value }));
  return slider;
}

export function applyCodeFont(id) {
  document.documentElement.dataset.codeFont = id;
  $("#code-font").value = id;
}

export function bindTheme() {
  for (const input of [$("#theme-surface"), $("#theme-accent")]) {
    input.addEventListener("input", pickThemeColors);
    // Diagrams wait for the final colour: "input" fires all along a drag in the colour picker.
    input.addEventListener("change", applyDiagramTheme);
  }
  $("#code-font").addEventListener("change", (event) => {
    applyCodeFont(event.target.value);
    call("set_pref", { key: "code_font", value: event.target.value });
  });
}
