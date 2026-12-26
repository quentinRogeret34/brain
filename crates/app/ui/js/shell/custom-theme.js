const BLACK = "#000000";
const WHITE = "#ffffff";
const READABLE = 4.5;
const SIGNALS = ["--ai", "--danger", "--warning"];

const channels = (hex) => [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));

function mix(from, to, share) {
  const target = channels(to);
  return `#${channels(from)
    .map((value, index) => Math.round(value + (target[index] - value) * share).toString(16).padStart(2, "0"))
    .join("")}`;
}

function luminance(hex) {
  const [red, green, blue] = channels(hex).map((value) => {
    const share = value / 255;
    return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * red + 0.7152 * green + 0.0722 * blue;
}

/** WCAG contrast ratio, from 1 to 21. */
export function contrast(a, b) {
  const [dark, light] = [luminance(a), luminance(b)].sort((x, y) => x - y);
  return (light + 0.05) / (dark + 0.05);
}

const isDarkColor = (color) => contrast(color, WHITE) > contrast(color, BLACK);

/** The closest colour to `color`, on its way to `ink`, that reads on every background. */
function readable(color, ink, backgrounds) {
  for (let share = 0; share < 1; share += 0.05) {
    const candidate = mix(color, ink, share);
    if (backgrounds.every((background) => contrast(candidate, background) >= READABLE)) return candidate;
  }
  return ink;
}

/** Every colour token of a theme, from the background and the accent the user picked. */
export function customTokens(colors, signals) {
  const dark = isDarkColor(colors.surface);
  const [ink, paper] = dark ? [WHITE, BLACK] : [BLACK, WHITE];

  // A mid-tone background leaves no room for four shades of text.
  let { surface } = colors;
  while (contrast(mix(surface, ink, 0.1), ink) < 8) surface = mix(surface, paper, 0.05);

  const canvas = mix(surface, BLACK, dark ? 0.18 : 0.07);
  const sunken = mix(surface, ink, 0.04);
  const hover = mix(surface, ink, 0.07);
  const active = mix(surface, ink, 0.1);
  const chip = mix(surface, ink, 0.06);
  const surfaces = [canvas, surface, sunken, hover, active, chip];

  const soften = (color) => mix(surface, color, dark ? 0.2 : 0.14);
  // Accent text is only written on these two, so the picked colour changes as little as possible.
  const accent = readable(colors.accent, ink, [surface, sunken]);
  const accentSoft = soften(accent);
  const text = (share) => readable(mix(surface, ink, share), ink, [...surfaces, accentSoft]);

  const nav = mix(accent, BLACK, dark ? 0.65 : 0.5);
  const tokens = {
    "--canvas": canvas,
    "--surface": surface,
    "--surface-sunken": sunken,
    "--surface-hover": hover,
    "--surface-active": active,
    "--border": active,
    "--border-strong": mix(surface, ink, 0.2),
    "--text": text(0.9),
    "--text-body": text(0.78),
    "--text-secondary": text(0.65),
    "--text-muted": text(0.56),
    "--accent": accent,
    "--accent-hover": mix(accent, ink, 0.18),
    "--accent-soft": accentSoft,
    "--accent-ink": readable(mix(accent, ink, 0.2), ink, [accentSoft]),
    "--on-accent": dark ? readable(mix(accent, BLACK, 0.85), BLACK, [accent]) : WHITE,
    "--nav-surface": nav,
    "--nav-raised": readable(mix(nav, WHITE, 0.25), BLACK, [WHITE]),
    "--nav-text": WHITE,
    "--nav-muted": readable(mix(nav, WHITE, 0.55), WHITE, [nav]),
    "--chip-bg": chip,
    "--chip-text": text(0.7),
  };
  for (const [name, color] of Object.entries(signals)) {
    const soft = soften(color);
    tokens[name] = readable(color, ink, [...surfaces, soft]);
    if (name !== "--ai") tokens[`${name}-soft`] = soft;
  }
  return tokens;
}

let painted = [];

/** Shared by the main window and the capture window. */
export function paintTheme(id, colors) {
  const root = document.documentElement;
  for (const name of painted) root.style.removeProperty(name);
  painted = [];
  if (id !== "custom") {
    if (id === "system") delete root.dataset.theme;
    else root.dataset.theme = id;
    return;
  }
  // Shadows, dark popovers and code colours come from the built-in theme of the same brightness.
  root.dataset.theme = isDarkColor(colors.surface) ? "nuit" : "graphite";
  const base = getComputedStyle(root);
  const tokens = customTokens(colors, Object.fromEntries(SIGNALS.map((name) => [name, base.getPropertyValue(name).trim()])));
  for (const [name, value] of Object.entries(tokens)) root.style.setProperty(name, value);
  painted = Object.keys(tokens);
}
