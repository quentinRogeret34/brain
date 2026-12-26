import { $, el, icon } from "../core/dom.js";
import { placeBelow } from "../core/menu.js";
import { openLink } from "../core/routes.js";
import { findByTitle, state } from "../core/state.js";
import { plainText } from "../core/text.js";
import { pageMeta, shortUrl } from "./page-meta.js";

let previewTimer = null;

export function hidePreview() {
  clearTimeout(previewTimer);
  previewTimer = null;
  const preview = $("#link-preview");
  preview.hidden = true;
  preview.classList.remove("is-mobile-pill");
}

function placePreview(anchor) {
  const preview = $("#link-preview");
  preview.hidden = false;
  const rect = anchor.getBoundingClientRect();
  const left = Math.max(8, Math.min(rect.left, window.innerWidth - preview.offsetWidth - 8));
  const below = rect.bottom + 8 + preview.offsetHeight < window.innerHeight;
  preview.style.left = `${left}px`;
  preview.style.top = `${below ? rect.bottom + 8 : rect.top - preview.offsetHeight - 8}px`;
}

function renderPagePreview(url, meta) {
  const image = meta?.image && el("img", { class: "link-preview-image", src: meta.image, alt: "" });
  image?.addEventListener("error", () => image.remove());
  $("#link-preview").replaceChildren(
    ...[
      image,
      el("div", { class: "link-preview-title", text: meta?.title || shortUrl(url) }),
      meta?.description && el("p", { class: "link-preview-body", text: meta.description }),
      el("p", { class: "link-preview-hint", text: `${meta?.site || new URL(url).hostname} · clic pour ouvrir, ⌥ clic pour modifier` }),
    ].filter(Boolean),
  );
}

export function hoverWebLink(url, anchor) {
  if (window.matchMedia("(pointer: coarse)").matches || state.platform?.mobile) return;
  clearTimeout(previewTimer);
  const timer = setTimeout(async () => {
    $("#link-preview").classList.remove("is-mobile-pill");
    renderPagePreview(url, null);
    placePreview(anchor);
    const meta = await pageMeta(url);
    if (!meta || previewTimer !== timer || !anchor.isConnected) return;
    renderPagePreview(url, meta);
    placePreview(anchor);
  }, 350);
  previewTimer = timer;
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
    placePreview(anchor);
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
