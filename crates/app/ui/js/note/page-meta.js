import { invoke } from "../core/backend.js";
import { state } from "../core/state.js";

const CACHE_KEY = "brain.pageMeta";
const CACHE_LIMIT = 300;
const CACHE_TTL_MS = 30 * 24 * 60 * 60 * 1000;
const pending = new Map();

function readCache() {
  try {
    return JSON.parse(localStorage.getItem(CACHE_KEY)) ?? {};
  } catch {
    return {};
  }
}

function writeCache(url, meta) {
  const entries = Object.entries({ ...readCache(), [url]: { ...meta, at: Date.now() } });
  const recent = entries.sort(([, a], [, b]) => b.at - a.at).slice(0, CACHE_LIMIT);
  try {
    localStorage.setItem(CACHE_KEY, JSON.stringify(Object.fromEntries(recent)));
  } catch {
    localStorage.removeItem(CACHE_KEY);
  }
}

function parseHead({ url, html }) {
  const page = new DOMParser().parseFromString(html, "text/html");
  const text = (value, limit) => (value ?? "").replace(/\s+/g, " ").trim().slice(0, limit);
  const meta = (...names) => {
    for (const name of names) {
      const content = page.querySelector(`meta[property="${name}"], meta[name="${name}"]`)?.content.trim();
      if (content) return content;
    }
    return "";
  };
  const secure = (address) => {
    if (!address || !URL.canParse(address, url)) return "";
    const { protocol, href } = new URL(address, url);
    return protocol === "https:" ? href : "";
  };
  const favicon = page.querySelector('link[rel~="icon" i][type="image/svg+xml"]') ?? page.querySelector('link[rel~="icon" i]');
  return {
    title: text(meta("og:title", "twitter:title") || page.title, 200),
    description: text(meta("og:description", "twitter:description", "description"), 400),
    site: text(meta("og:site_name"), 80),
    image: secure(meta("og:image:secure_url", "og:image", "twitter:image")),
    icon: secure(favicon?.getAttribute("href") || "/favicon.ico"),
  };
}

export function cachedPageMeta(url) {
  const meta = readCache()[url];
  return meta && Date.now() - meta.at < CACHE_TTL_MS ? meta : null;
}

/** Title, description, image and icon of a page, or null. A private note never makes a request. */
export async function pageMeta(url) {
  const cached = cachedPageMeta(url);
  if (cached || state.note?.private) return cached;
  if (!pending.has(url)) {
    const request = invoke("fetch_page_head", { url })
      .then((head) => {
        const meta = parseHead(head);
        writeCache(url, meta);
        return meta;
      })
      .catch(() => null);
    pending.set(url, request);
  }
  return pending.get(url);
}

export function shortUrl(url) {
  const { hostname, pathname } = new URL(url);
  return hostname.replace(/^www\./, "") + pathname.replace(/\/$/, "");
}
