import { $, el, icon } from "./dom.js";
import { state } from "./state.js";

/** One line on what just happened, with an optional second line (`detail`) and a way to undo or open it. */
export function toast(message, { error = false, icon: iconName, detail, action, onAction, sticky = false } = {}) {
  // Failures read "Export impossible : <reason>", and the reason can be long.
  const failure = error && !detail && /^(.{1,40}? impossible) : (.+)$/s.exec(message);
  if (failure) [, message, detail] = failure;

  const stack = $("#toasts");
  // A new message replaces the previous one, unless that one still offers something to do.
  const limit = state.platform?.mobile ? 1 : 3;
  const previous = [...stack.children].filter((node) => !node.classList.contains("is-leaving"));
  previous.forEach((node, index) => {
    if (node.dataset.keep === undefined || index <= previous.length - limit) node.remove();
  });

  let timer = null;
  const close = () => {
    clearTimeout(timer);
    node.classList.add("is-leaving");
    setTimeout(() => node.remove(), 150);
  };
  const closeIn = (ms) => {
    if (!sticky) timer = setTimeout(close, ms);
  };
  const node = el(
    "div",
    { class: error ? "toast is-error" : "toast", role: error ? "alert" : "status", "data-keep": Boolean(action || sticky) },
    el("span", { class: "toast-icon" }, icon(iconName ?? (error ? "alert" : "check"))),
    el("div", { class: "toast-text" }, el("p", { text: message }), detail && el("p", { class: "toast-detail", text: detail })),
    action &&
      el("button", {
        type: "button",
        class: "toast-action",
        text: action,
        onclick: () => {
          close();
          onAction();
        },
      }),
    (sticky || error) && el("button", { type: "button", class: "icon-btn icon-btn-sm toast-close", "aria-label": "Fermer", title: "Fermer", onclick: close }, icon("x")),
  );
  node.addEventListener("mouseenter", () => clearTimeout(timer));
  node.addEventListener("mouseleave", () => closeIn(2000));
  let startY = 0;
  node.addEventListener("touchstart", (event) => (startY = event.touches[0].clientY), { passive: true });
  node.addEventListener("touchend", (event) => event.changedTouches[0].clientY - startY > 24 && close(), { passive: true });
  stack.append(node);
  closeIn(error ? 8000 : action ? 6000 : 3000);
}

export function bindToasts() {
  new ResizeObserver(([entry]) => document.body.style.setProperty("--toasts-height", `${entry.contentRect.height}px`)).observe($("#toasts"));
}
