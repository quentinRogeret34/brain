import { call } from "../core/backend.js";
import { el, icon } from "../core/dom.js";
import { hidePreview, hoverLink, hoverWebLink } from "./link-preview.js";
import { cachedPageMeta, pageMeta, shortUrl } from "./page-meta.js";

export function openWebLink(url) {
  hidePreview();
  call("open_link", { url });
}

function paintChip(chip, { url, label }, meta) {
  const favicon = meta?.icon ? el("img", { class: "mention-chip-favicon", src: meta.icon, alt: "" }) : null;
  favicon?.addEventListener("error", () => favicon.replaceWith(icon("globe")));
  const external = icon("external-link");
  external.classList.add("mention-chip-ext");
  chip.replaceChildren(
    favicon || icon("globe"),
    el("span", { class: "mention-chip-label", text: label || meta?.title || shortUrl(url) }),
    external,
  );
}

/** For the lists, which mix private notes with the others: shows what is already known of the page, and never loads it. */
export function createListLinkChip(link) {
  const chip = el("span", { class: "mention-chip is-clickable", role: "link", title: link.url });
  paintChip(chip, link, cachedPageMeta(link.url));
  return chip;
}

export function createWebLinkChip({ url, label, onResize }) {
  const chip = el("span", {
    class: "mention-chip is-clickable",
    role: "link",
    "aria-description": url,
    onmouseenter: () => hoverWebLink(url, chip),
    onmouseleave: () => hoverLink(null),
  });
  const cached = cachedPageMeta(url);
  paintChip(chip, { url, label }, cached);
  if (!cached) {
    pageMeta(url).then((meta) => {
      if (!meta) return;
      paintChip(chip, { url, label }, meta);
      onResize();
    });
  }
  return chip;
}
