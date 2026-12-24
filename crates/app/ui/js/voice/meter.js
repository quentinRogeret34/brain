import { pad2 } from "../core/dates.js";
import { el } from "../core/dom.js";

const WAVE_BARS = 40;
const WAVE_STEP = 70;

/** The voice as a moving wave, and how long it has been going. */
export function createMeter() {
  const bars = Array.from({ length: WAVE_BARS }, () => el("span"));
  const levels = new Array(WAVE_BARS).fill(0);
  const clock = el("p", { class: "voice-time", role: "timer", hidden: true });
  const node = el("div", { class: "voice-meter" }, el("div", { class: "voice-wave", "aria-hidden": "true" }, ...bars), clock);
  let peak = 0;
  let shownAt = 0;
  let ticking = null;
  const draw = () => bars.forEach((bar, i) => (bar.style.transform = `scaleY(${Math.max(0.08, levels[i]).toFixed(2)})`));

  function push(level) {
    peak = Math.max(peak, level);
    const now = performance.now();
    if (now - shownAt < WAVE_STEP) return;
    shownAt = now;
    levels.shift();
    levels.push(peak);
    peak = 0;
    draw();
  }

  function flatten() {
    levels.fill(0);
    draw();
  }

  function startClock() {
    stopClock();
    const startedAt = Date.now();
    const tick = () => {
      if (!node.isConnected) return stopClock();
      const seconds = Math.floor((Date.now() - startedAt) / 1000);
      clock.textContent = `${Math.floor(seconds / 60)}:${pad2(seconds % 60)}`;
    };
    clock.hidden = false;
    tick();
    ticking = setInterval(tick, 250);
  }

  function stopClock() {
    clearInterval(ticking);
    ticking = null;
  }

  draw();
  return { node, clock, push, flatten, startClock, stopClock };
}
