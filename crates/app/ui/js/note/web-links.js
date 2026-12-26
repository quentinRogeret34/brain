import { call } from "../core/backend.js";
import { el, icon } from "../core/dom.js";
import { hidePreview, hoverLink, hoverWebLink } from "./link-preview.js";
import { cachedPageMeta, pageMeta, shortUrl } from "./page-meta.js";

export function openWebLink(url) {
  hidePreview();
  call("open_link", { url });
}

export function createWebLinkChip({ url, label, onResize }) {
  const chip = el("span", {
    class: "mention-chip is-clickable",
    role: "link",
    "aria-description": url,
    onmouseenter: () => hoverWebLink(url, chip),
    onmouseleave: () => hoverLink(null),
  });
  const paint = (meta) => {
    const favicon = meta?.icon && el("img", { class: "mention-chip-favicon", src: meta.icon, alt: "" });
    favicon?.addEventListener("error", () => favicon.replaceWith(icon("globe")));
    const external = icon("external-link");
    external.classList.add("mention-chip-ext");
    chip.replaceChildren(
      favicon || icon("globe"),
      el("span", { class: "mention-chip-label", text: label || meta?.title || shortUrl(url) }),
      external,
    );
  };
  const cached = cachedPageMeta(url);
  paint(cached);
  if (!cached) {
    pageMeta(url).then((meta) => {
      if (!meta) return;
      paint(meta);
      onResize();
    });
  }
  return chip;
}
