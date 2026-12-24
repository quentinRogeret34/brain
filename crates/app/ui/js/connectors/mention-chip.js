import { icon } from "../core/dom.js";
import { CONNECTOR_NAMES, KIND_ICONS, KIND_LABELS, connectorLogo } from "./logos.js";
import { safeHttpUrl } from "./resources.js";

export function createMentionChip({ connector, kind, title, url, editable = false } = {}) {
  const conn = (connector || "local_files").toLowerCase();
  const k = (kind || "file").toLowerCase();
  const rawTitle = (title || "").trim();
  const safeUrl = safeHttpUrl(url);
  const isFileUrl = typeof url === "string" && /^file:\/\//i.test(url.trim());

  const chip = document.createElement(safeUrl && !editable ? "a" : "span");
  chip.className = `mention-chip is-conn-${conn} is-kind-${k}${safeUrl ? " is-clickable" : ""}`;
  if (safeUrl) {
    chip.dataset.url = safeUrl;
    if (!editable) {
      chip.href = safeUrl;
      chip.target = "_blank";
      chip.rel = "noopener noreferrer";
    }
  }
  const connLabel = CONNECTOR_NAMES[conn] ?? conn;
  const kindLabel = KIND_LABELS[k] ?? k;
  chip.title = safeUrl
    ? `${connLabel} · ${kindLabel} — ${safeUrl}${editable ? " (clic pour ouvrir · ⌥clic pour éditer)" : ""}`
    : `${connLabel} · ${kindLabel}${rawTitle ? ` — ${rawTitle}` : ""}`;

  // Leading visual: thumbnail for image mentions, otherwise connector brand logo
  if (k === "image" && (safeUrl || isFileUrl)) {
    const thumbWrap = document.createElement("span");
    thumbWrap.className = "mention-chip-thumb";
    const img = document.createElement("img");
    img.src = safeUrl || url.trim();
    img.alt = "";
    img.loading = "lazy";
    img.addEventListener("error", () => {
      thumbWrap.replaceWith(connectorLogo(conn, "image"));
    });
    thumbWrap.append(img);
    chip.append(thumbWrap);
  } else {
    chip.append(connectorLogo(conn, KIND_ICONS[k] ?? "plug"));
  }

  // Tailored inner layout per resource kind
  if (k === "commit") {
    const m = /^([0-9a-f]{6,10})\b\s*(.*)$/i.exec(rawTitle);
    if (m) {
      const sha = document.createElement("span");
      sha.className = "mention-chip-code";
      sha.textContent = m[1];
      chip.append(sha);
      if (m[2]) {
        const lbl = document.createElement("span");
        lbl.className = "mention-chip-label";
        lbl.textContent = m[2];
        chip.append(lbl);
      }
    } else {
      const lbl = document.createElement("span");
      lbl.className = "mention-chip-code";
      lbl.textContent = rawTitle || "commit";
      chip.append(lbl);
    }
  } else if (k === "branch") {
    const branchGlyph = icon("git-branch");
    branchGlyph.classList.add("mention-chip-kind-icon");
    chip.append(branchGlyph);
    const lbl = document.createElement("span");
    lbl.className = "mention-chip-mono";
    lbl.textContent = rawTitle || "branch";
    chip.append(lbl);
  } else if (k === "pr") {
    const prGlyph = icon("git-pull-request");
    prGlyph.classList.add("mention-chip-kind-icon");
    chip.append(prGlyph);
    const m = /^([#!]\d+)\b\s*(.*)$/.exec(rawTitle);
    if (m) {
      const num = document.createElement("span");
      num.className = "mention-chip-code";
      num.textContent = m[1];
      chip.append(num);
      if (m[2]) {
        const lbl = document.createElement("span");
        lbl.className = "mention-chip-label";
        lbl.textContent = m[2];
        chip.append(lbl);
      }
    } else {
      const lbl = document.createElement("span");
      lbl.className = "mention-chip-label";
      lbl.textContent = rawTitle || "PR";
      chip.append(lbl);
    }
  } else if (k === "issue") {
    const m = /^([A-Z]{2,10}-\d+|#\d+)\b\s*(.*)$/.exec(rawTitle);
    if (m) {
      const key = document.createElement("span");
      key.className = "mention-chip-code";
      key.textContent = m[1];
      chip.append(key);
      if (m[2]) {
        const lbl = document.createElement("span");
        lbl.className = "mention-chip-label";
        lbl.textContent = m[2];
        chip.append(lbl);
      }
    } else {
      const lbl = document.createElement("span");
      lbl.className = "mention-chip-label";
      lbl.textContent = rawTitle || "issue";
      chip.append(lbl);
    }
  } else if (k === "file") {
    const lbl = document.createElement("span");
    lbl.className = "mention-chip-mono";
    lbl.textContent = rawTitle || "fichier";
    chip.append(lbl);
  } else {
    const lbl = document.createElement("span");
    lbl.className = "mention-chip-label";
    lbl.textContent = rawTitle || connLabel;
    chip.append(lbl);
  }

  if (safeUrl) {
    const ext = icon("external-link");
    ext.classList.add("mention-chip-ext");
    chip.append(ext);
  }

  return chip;
}
