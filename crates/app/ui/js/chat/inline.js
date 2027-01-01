import { createMentionChip } from "../connectors/mention-chip.js";
import { el, icon } from "../core/dom.js";
import { openLink } from "../core/routes.js";
import { findByTitle } from "../core/state.js";
import { EM, STRONG } from "../core/text.js";
import { AGENT_MENTION } from "./agents.js";

function parseMentionLabel(raw) {
  const m = /^@([a-z0-9_]+):([a-z]+)\s+(.+)$/.exec(raw || "");
  if (!m) return null;
  return { connector: m[1], kind: m[2], title: m[3].trim() };
}

export const NOTE_MENTION = /\[\[([^\[\]\n|]+)(?:\|([^\[\]\n]+))?\]\]/g;

/** A note named in a message. It is dashed when no note has that title. */
export function noteChip(title, label = title) {
  const item = findByTitle(title);
  return el(
    "button",
    {
      type: "button",
      class: item ? "chat-note" : "chat-note is-missing",
      title: item ? `Ouvrir « ${title} »` : `Aucune note ne s'appelle « ${title} ». Cliquer pour la créer.`,
      onclick: async (event) => {
        const chip = event.currentTarget;
        await openLink(title);
        if (!item) chip.replaceWith(noteChip(title, label));
      },
    },
    icon(item?.private ? "lock" : item ? "lines" : "plus"),
    el("span", { class: "chat-note-label", text: label }),
  );
}

const RESOURCE_OR_NOTE = /\[@([a-z0-9_]+):([a-z]+)\s+([^\]]+)\]\(([^)\s]+)\)|`@([a-z0-9_]+):([a-z]+)\s+([^`\n]+)`|\[\[([^\[\]\n|]+)(?:\|([^\[\]\n]+))?\]\]/g;
const USER_MENTION = new RegExp(`${RESOURCE_OR_NOTE.source}|${AGENT_MENTION.source}`, "giu");

export function renderUserMentions(text) {
  const frag = document.createDocumentFragment();
  let last = 0;
  for (const m of (text || "").matchAll(USER_MENTION)) {
    if (m.index > last) frag.append(document.createTextNode(text.slice(last, m.index)));
    last = m.index + m[0].length;
    if (m[10]) {
      frag.append(el("span", { class: "chat-agent", text: m[0] }));
      continue;
    }
    if (m[8]) {
      frag.append(noteChip(m[8].trim(), (m[9] ?? m[8]).trim()));
      continue;
    }
    const data = m[1]
      ? { connector: m[1], kind: m[2], title: m[3].trim(), url: m[4] }
      : { connector: m[5], kind: m[6], title: m[7].trim(), url: null };
    if (createMentionChip) {
      frag.append(createMentionChip(data));
    } else {
      frag.append(document.createTextNode(m[0]));
    }
  }
  if (last < (text || "").length) frag.append(document.createTextNode(text.slice(last)));
  return frag;
}

const INLINE = new RegExp(
  `${/\[\[([^\]|]+)(?:\|([^\]]+))?\]\]|`([^`\n]+)`/.source}|${STRONG.source}|${EM.source}|${/\[([^\]\n]+)\]\((https?:\/\/[^\s)]+)\)/.source}`,
  "g",
);

export function renderInline(text) {
  const frag = document.createDocumentFragment();
  const tokenRe = new RegExp(INLINE);
  let last = 0;
  let match;
  while ((match = tokenRe.exec(text)) !== null) {
    if (match.index > last) {
      frag.append(document.createTextNode(text.slice(last, match.index)));
    }
    if (match[1] !== undefined) {
      frag.append(noteChip(match[1].trim(), (match[2] ?? match[1]).trim()));
    } else if (match[3] !== undefined) {
      const mention = parseMentionLabel(match[3]);
      if (mention && createMentionChip) {
        frag.append(createMentionChip(mention));
      } else {
        frag.append(el("code", { class: "chat-inline-code", text: match[3] }));
      }
    } else if (match[4] !== undefined) {
      frag.append(el("strong", { class: "chat-strong" }, renderInline(match[4])));
    } else if (match[5] !== undefined) {
      frag.append(el("em", {}, renderInline(match[5])));
    } else if (match[6] !== undefined && match[7] !== undefined) {
      const mention = parseMentionLabel(match[6]);
      if (mention && createMentionChip) {
        frag.append(createMentionChip({ ...mention, url: match[7] }));
      } else {
        frag.append(
          el("a", {
            class: "chat-ext-link",
            href: match[7],
            target: "_blank",
            rel: "noopener noreferrer",
            text: match[6],
          }),
        );
      }
    }
    last = tokenRe.lastIndex;
  }
  if (last < text.length) {
    frag.append(document.createTextNode(text.slice(last)));
  }
  return frag;
}
