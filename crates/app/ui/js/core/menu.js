import { $, el, icon } from "./dom.js";

let menuAnchor = null;
let pressedMenuButton = false;

/** What closes with the menu: each part of the app adds the layers it owns. */
const layers = [];

export const addFloatingLayer = (close) => layers.push(close);

export function placeBelow(layer, anchor, align) {
  layer.hidden = false;
  // The space left on its right limits the width of a layer.
  layer.style.left = "0";
  const rect = anchor.getBoundingClientRect();
  const width = layer.offsetWidth;
  const height = layer.offsetHeight;
  let left = align === "end" ? rect.right - width : rect.left;
  left = Math.max(8, Math.min(left, window.innerWidth - width - 8));
  const fitsBelow = rect.bottom + 8 + height <= window.innerHeight - 8;
  const top = fitsBelow ? rect.bottom + 8 : Math.max(8, rect.top - height - 8);
  layer.style.left = `${left}px`;
  layer.style.top = `${top}px`;
  layer.style.setProperty("--arrow-x", `${rect.left + rect.width / 2 - left}px`);
}

export function openMenu(anchor, options, currentValue, onPick, footer) {
  closeFloating();
  menuAnchor = anchor;
  const menu = $("#board-menu");
  menu.replaceChildren(
    ...options.map((option) => {
      if (option.separator) return el("div", { class: "menu-sep" });
      if (option.heading) return el("p", { class: "menu-heading", text: option.heading });
      const current = option.current ?? option.value === currentValue;
      const check = current ? icon("check") : null;
      check?.classList.add("check");
      return el(
        "button",
        {
          class: "menu-item",
          role: "menuitem",
          "data-status": option.status === undefined ? null : option.status ?? "",
          onclick: async () => {
            closeFloating();
            if (!current) await onPick(option.value);
          },
        },
        option.status === undefined ? null : el("span", { class: "status-dot" }),
        option.icon ? (typeof option.icon === "string" ? icon(option.icon) : option.icon) : null,
        el("span", { text: option.label }),
        check,
      );
    }),
  );
  if (footer) menu.append(footer);
  placeBelow(menu, anchor, "start");
}

export function moveMenuFocus(step) {
  const items = [...document.querySelectorAll("#board-menu .menu-item")];
  const index = items.indexOf(document.activeElement);
  items[index < 0 && step < 0 ? items.length - 1 : (index + step + items.length) % items.length]?.focus();
}

export function closeFloating() {
  $("#board-menu").hidden = true;
  for (const close of layers) close();
}

// Pressing the button of an open menu closes it. The press is noted before the listener below
// closes the menu, otherwise the click that follows would open it again.
const isMenuButton = (target) => !$("#board-menu").hidden && Boolean(menuAnchor?.contains(target));

export function bindMenu() {
  document.addEventListener("pointerdown", (event) => (pressedMenuButton = isMenuButton(event.target)), true);
  document.addEventListener(
    "click",
    (event) => {
      const closes = event.detail === 0 ? isMenuButton(event.target) : pressedMenuButton && menuAnchor?.contains(event.target);
      pressedMenuButton = false;
      if (!closes) return;
      event.stopPropagation();
      event.preventDefault();
      closeFloating();
    },
    true,
  );
}
