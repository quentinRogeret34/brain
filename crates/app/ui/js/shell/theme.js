import { call } from "../core/backend.js";
import { $, autosize, el } from "../core/dom.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { onThemeChanged } from "../diagrams/mermaid.js";

export let savedTheme = "system";

const THEMES = [
  { id: "system", label: "Système", colors: ["#efede9", "#fffefc", "#2c6a61"] },
  { id: "papier", label: "Papier", colors: ["#ebe4d6", "#fbf7ee", "#8a4b2a"] },
  { id: "graphite", label: "Graphite", colors: ["#e9ebee", "#ffffff", "#2f4a6d"] },
  { id: "nuit", label: "Nuit", colors: ["#131416", "#1b1c1f", "#8fb3e3"] },
];

export function applyTheme(id) {
  state.theme = id;
  if (id === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = id;
  renderThemePicker();
  onThemeChanged();
}

export function restoreTheme(id) {
  savedTheme = id;
  applyTheme(id);
}

export async function saveTheme(id) {
  savedTheme = id;
  await call("set_pref", { key: "theme", value: id });
}

export function cycleTheme() {
  const index = THEMES.findIndex((t) => t.id === state.theme);
  const next = THEMES[(index + 1) % THEMES.length];
  applyTheme(next.id);
  saveTheme(next.id);
  toast(`Thème : ${next.label}`);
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
        el("span", { class: "theme-swatch" }, ...theme.colors.map((c) => el("span", { style: `background:${c}` }))),
        theme.label,
      ),
    ),
  );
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
  $("#code-font").addEventListener("change", (event) => {
    applyCodeFont(event.target.value);
    call("set_pref", { key: "code_font", value: event.target.value });
  });
}
