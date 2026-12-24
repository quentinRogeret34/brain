import { call, invoke } from "../core/backend.js";
import { el } from "../core/dom.js";
import { state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { renderHomeDay } from "../home/day.js";
import { remState } from "./reminders.js";

export async function renderReminderSettings(container) {
  if (!container) return;
  const cfg = await invoke("get_daily_ritual").catch(() => remState.ritual);
  remState.ritual = cfg;

  const enabled = el("input", { type: "checkbox", checked: Boolean(cfg.enabled) });
  const time = el("input", { class: "input input-sm ritual-time-input", type: "time", value: cfg.time || "18:30" });
  const weekdays = el("input", { type: "checkbox", checked: Boolean(cfg.weekdays_only) });
  const testBtn = el("button", {
    type: "button",
    class: "btn btn-secondary btn-sm",
    text: "Tester une notification",
    onclick: async () => {
      try {
        await invoke("send_test_notification");
        toast("Notification de test envoyée");
      } catch (err) {
        toast(`Notification impossible : ${err}`, { error: true });
      }
    },
  });

  remState.settingsRefs = { enabled, time, weekdays };
  container.replaceChildren(
    el(
      "div",
      { class: "ritual-settings-clean" },
      el(
        "div",
        { class: "settings-row" },
        el(
          "div",
          { class: "settings-row-text" },
          el("span", { class: "field-label", text: "Activer le rappel quotidien" }),
          el("span", { class: "field-hint", text: "Propose d'ouvrir la note de demain et reporter les tâches non terminées." }),
        ),
        el("label", { class: "settings-switch" }, enabled, el("span", { class: "settings-switch-track" })),
      ),
      el(
        "div",
        { class: "settings-row" },
        el(
          "div",
          { class: "settings-row-text" },
          el("span", { class: "field-label", text: "Heure du rituel" }),
          el("span", { class: "field-hint", text: "Heure locale à laquelle la notification est envoyée." }),
        ),
        time,
      ),
      el(
        "div",
        { class: "settings-row" },
        el(
          "div",
          { class: "settings-row-text" },
          el("span", { class: "field-label", text: "Jours ouvrés uniquement" }),
          el("span", { class: "field-hint", text: "Désactive le rappel le samedi et le dimanche." }),
        ),
        el("label", { class: "settings-switch" }, weekdays, el("span", { class: "settings-switch-track" })),
      ),
      el(
        "div",
        { class: "settings-row" },
        el(
          "div",
          { class: "settings-row-text" },
          el("span", { class: "field-label", text: state.platform?.os === "ios" ? "Notifications iPhone" : "Notifications macOS" }),
          el("span", { class: "field-hint", text: "Vérifie que les autorisations système sont actives." }),
        ),
        testBtn,
      ),
    ),
  );
}

export async function saveReminderSettings() {
  const refs = remState.settingsRefs;
  if (!refs) return;
  const next = {
    enabled: Boolean(refs.enabled.checked),
    time: refs.time.value || "18:30",
    weekdays_only: Boolean(refs.weekdays.checked),
    last_fired_date: remState.ritual?.last_fired_date ?? null,
  };
  remState.ritual = next;
  await call("save_daily_ritual", { config: next });
  renderHomeDay();
}
