import { pad2 } from "../core/dates.js";
import { $ } from "../core/dom.js";
import { state } from "../core/state.js";
import { editor } from "../note/editor.js";

let focusTimer = null;

export function toggleFocus(force) {
  const on = force ?? !document.body.classList.contains("focus-mode");
  if (on && state.view !== "note") return;
  document.body.classList.toggle("focus-mode", on);
  $("#focus-chip").hidden = !on;
  clearInterval(focusTimer);
  if (!on) return;
  const start = Date.now();
  const tick = () => {
    const seconds = Math.floor((Date.now() - start) / 1000);
    $("#focus-timer").textContent = `${pad2(Math.floor(seconds / 60))}:${pad2(seconds % 60)}`;
  };
  tick();
  focusTimer = setInterval(tick, 1000);
  editor.focus();
}

export function bindFocusMode() {
  $("#focus-exit").addEventListener("click", () => toggleFocus(false));
}
