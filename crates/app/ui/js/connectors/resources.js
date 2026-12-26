import { invoke } from "../core/backend.js";
import { openChat } from "../core/routes.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { editor } from "../note/editor.js";

const SEARCH_CACHE_TTL_MS = 250;
const searchCache = new Map();

export function invalidateCache() {
  searchCache.clear();
}

function pruneCache() {
  if (searchCache.size <= 32) return;
  const now = Date.now();
  for (const [key, entry] of searchCache.entries()) {
    if (now - entry.at > SEARCH_CACHE_TTL_MS) searchCache.delete(key);
  }
}

export async function searchResources(query, kind, { connector = null, limit = 12 } = {}) {
  const q = typeof query === "string" ? query.trim() : "";
  const k = kind || null;
  const conn = connector || null;
  const lim = Number.isFinite(limit) && limit > 0 ? limit : 12;
  const cacheKey = `${q}\0${k ?? ""}\0${conn ?? ""}\0${lim}`;
  const now = Date.now();
  const cached = searchCache.get(cacheKey);
  if (cached && now - cached.at < SEARCH_CACHE_TTL_MS) {
    return cached.promise;
  }
  pruneCache();
  const pending = invoke("connector_search", {
    query: q,
    kind: k,
    connector: conn,
    limit: lim,
  })
    .then((res) => (Array.isArray(res) ? res : []))
    .catch(() => {
      searchCache.delete(cacheKey);
      return [];
    });
  searchCache.set(cacheKey, { at: now, promise: pending });
  return pending;
}

export function safeHttpUrl(url) {
  if (typeof url !== "string") return null;
  const trimmed = url.trim();
  if (/^https?:\/\//i.test(trimmed)) return trimmed;
  return null;
}

export function resolveThumbSrc(preview) {
  if (typeof preview !== "string" || !preview.trim()) return null;
  const trimmed = preview.trim();
  if (/^(https?:\/\/|data:image\/|asset:\/\/)/i.test(trimmed)) return trimmed;
  if (trimmed.startsWith("file://")) {
    const convert = window.__TAURI__?.core?.convertFileSrc;
    if (typeof convert === "function") {
      try {
        const decoded = decodeURIComponent(trimmed.replace(/^file:\/\//, ""));
        return convert(decoded);
      } catch {
        return null;
      }
    }
  }
  return null;
}

function closeConnectorsDialog() {
  const dialog = document.getElementById("connectors");
  if (dialog && dialog.open) dialog.close();
}

export async function mentionResource(resource) {
  const markdown = resource.markdown || `@${resource.connector}:${resource.kind} ${resource.title}`;
  const hasOpenNote =
    state.view === "note" &&
    Boolean(state.note) &&
    Boolean(editor.view);

  if (hasOpenNote) {
    const sel = editor.view.state.selection.main;
    const from = sel.from;
    const to = sel.to;
    const doc = editor.getDoc();
    const needsSpaceBefore = from > 0 && !/\s/.test(doc.slice(from - 1, from));
    const insert = `${needsSpaceBefore ? " " : ""}${markdown} `;
    editor.view.dispatch({
      changes: { from, to, insert },
      selection: { anchor: from + insert.length },
    });
    closeConnectorsDialog();
    editor.view.focus();
    toast("Mention insérée dans la note");
    return;
  }

  try {
    await navigator.clipboard.writeText(markdown);
    toast("Mention copiée dans le presse-papiers");
  } catch {
    toast("Impossible de copier la mention", { error: true });
  }
}

export async function sendResourceToChat(resource) {
  const markdown = resource.markdown || resource.title;
  closeConnectorsDialog();
  await openChat({ prompt: `Analyse : ${markdown}` });
}
