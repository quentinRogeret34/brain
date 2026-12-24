import { el } from "../core/dom.js";
import { hasSecret } from "./state.js";

export function labeled(label, input, hint) {
  return el(
    "label",
    { class: "field" },
    el("span", { class: "field-label", text: label }),
    input,
    hint ? el("span", { class: "field-hint", text: hint }) : null,
  );
}

export function textInput(value, placeholder, type = "text") {
  return el("input", { class: "input", type, autocomplete: "off", value, placeholder });
}

/** Secrets never leave the keychain: the field only tells whether one is stored. */
export function secretInput(key, placeholder, stored = "Enregistrée") {
  return el("input", { class: "input", type: "password", autocomplete: "off", placeholder: hasSecret(key) ? stored : placeholder });
}

export function presetBar(label, presets, onPick) {
  return el(
    "div",
    { class: "sync-presets" },
    el("span", { class: "sync-presets-label", text: label }),
    ...presets.map((preset) => el("button", { type: "button", class: "sync-preset-chip", text: preset.label, onclick: () => onPick(preset) })),
  );
}

export function advanced(summary, ...children) {
  return el("details", { class: "sync-advanced" }, el("summary", { class: "sync-advanced-toggle", text: summary }), ...children);
}

export const textOf = (input, fallback = "") => input?.value.trim() || fallback;
