import { $, el, icon } from "../core/dom.js";
import { placeBelow } from "../core/menu.js";
import { findByTitle, state } from "../core/state.js";
import { plainText } from "../core/text.js";
import { openLink } from "./links.js";

let previewTimer = null;

export function hidePreview() {
  clearTimeout(previewTimer);
  const preview = $("#link-preview");
  preview.hidden = true;
  preview.classList.remove("is-mobile-pill");
}

export function hoverLink(title, anchor) {
  if (window.matchMedia("(pointer: coarse)").matches || state.platform?.mobile) return;
  clearTimeout(previewTimer);
  if (!title) {
    previewTimer = setTimeout(() => ($("#link-preview").hidden = true), 120);
    return;
  }
  previewTimer = setTimeout(() => {
    const item = findByTitle(title);
    const preview = $("#link-preview");
    preview.classList.remove("is-mobile-pill");
    const body = item ? plainText(item.body) : "";
    preview.replaceChildren(
      el("div", { class: "link-preview-title", text: item ? item.title : title }),
      body ? el("p", { class: "link-preview-body", text: body }) : null,
      el("p", {
        class: "link-preview-hint",
        text: item ? "⌘ clic pour ouvrir" : "Cette note n'existe pas encore. ⌘ clic pour la créer.",
      }),
    );
    preview.hidden = false;
    const rect = anchor.getBoundingClientRect();
    const left = Math.max(8, Math.min(rect.left, window.innerWidth - preview.offsetWidth - 8));
    const below = rect.bottom + 8 + preview.offsetHeight < window.innerHeight;
    preview.style.left = `${left}px`;
    preview.style.top = `${below ? rect.bottom + 8 : rect.top - preview.offsetHeight - 8}px`;
  }, 350);
}

export function bindLinkPreview() {
  $("#body")?.addEventListener("click", (event) => {
    const coarse = window.matchMedia("(pointer: coarse)").matches || Boolean(state.platform?.mobile);
    if (!coarse) return;
    const link = event.target.closest(".cm-wikilink");
    if (!link) return;
    const title = link.dataset.title;
    if (!title) return;
    const preview = $("#link-preview");
    if (!preview) return;
    preview.classList.add("is-mobile-pill");
    preview.replaceChildren(
      el("span", { class: "link-preview-title", text: title }),
      el(
        "button",
        {
          type: "button",
          class: "btn btn-primary btn-sm",
          onclick: () => {
            hidePreview();
            openLink(title);
          },
        },
        "Ouvrir",
        icon("arrow-right"),
      ),
    );
    placeBelow(preview, link, "start");
  });
}
