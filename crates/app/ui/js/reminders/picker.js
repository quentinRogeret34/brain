import { call } from "../core/backend.js";
import { el, icon } from "../core/dom.js";
import { toast } from "../core/toast.js";
import { editor } from "../note/editor.js";
import { refreshReminders, remState } from "./reminders.js";
import { formatCanonicalTag, formatReminderLabel, localDateKey, localTimeStr, parseSpec, presetTimestamps } from "./tags.js";

export function closeReminderPopover() {
  const pop = document.getElementById("reminder-popover");
  if (pop) pop.hidden = true;
  if (remState.popoverCleanup) {
    remState.popoverCleanup();
    remState.popoverCleanup = null;
  }
}

function placeReminderPopover(pop, anchor) {
  pop.hidden = false;
  if (window.innerWidth <= 768) {
    pop.style.left = "";
    pop.style.top = "";
    return;
  }
  const rect = anchor
    ? anchor.getBoundingClientRect()
    : { left: window.innerWidth / 2 - 140, top: window.innerHeight / 3, bottom: window.innerHeight / 3, right: window.innerWidth / 2 + 140 };
  const w = pop.offsetWidth || 300;
  const h = pop.offsetHeight || 280;
  const left = Math.max(12, Math.min(rect.left, window.innerWidth - w - 12));
  const spaceBelow = window.innerHeight - rect.bottom - 12;
  const top = spaceBelow >= h ? rect.bottom + 6 : Math.max(12, rect.top - h - 6);
  pop.style.left = `${left}px`;
  pop.style.top = `${top}px`;
}

export function openReminderPicker({
  anchor,
  title = "Programmer un rappel",
  initialMs = null,
  initialRecurrence = null,
  allowRemove = false,
  allowEditRaw = false,
  onSave,
  onRemove,
  onEditRaw,
}) {
  closeReminderPopover();
  const pop = document.getElementById("reminder-popover");
  if (!pop) return;

  const presets = presetTimestamps();
  const start = new Date(initialMs || presets.tomorrowMorning);
  const dateInput = el("input", { class: "input input-sm", type: "date", value: localDateKey(start) });
  const timeInput = el("input", { class: "input input-sm", type: "time", value: localTimeStr(start) });
  const recSelect = el(
    "select",
    {},
    el("option", { value: "", text: "Une seule fois" }),
    el("option", { value: "daily", text: "Tous les jours" }),
    el("option", { value: "weekdays", text: "Jours ouvrés (lun–ven)" }),
    el("option", { value: "weekly", text: "Chaque semaine" }),
    el("option", { value: "monthly", text: "Chaque mois" }),
  );
  recSelect.value = initialRecurrence || "";

  const quickInput = el("input", {
    class: "input input-sm",
    type: "text",
    placeholder: "Ex. demain 8h30, vendredi 14h, tous les jours 18h30…",
    autocomplete: "off",
  });
  const quickPreview = el("div", { class: "reminder-quick-preview" });

  quickInput.addEventListener("input", () => {
    const parsed = parseSpec(quickInput.value);
    if (!parsed) {
      quickPreview.textContent = "";
      return;
    }
    const d = new Date(parsed.remindAt);
    dateInput.value = localDateKey(d);
    timeInput.value = localTimeStr(d);
    if (parsed.recurrence) recSelect.value = parsed.recurrence;
    quickPreview.textContent = `→ ${formatReminderLabel(parsed.remindAt, parsed.recurrence || recSelect.value || null).label}`;
  });

  const commit = () => {
    const parsedQuick = quickInput.value.trim() ? parseSpec(quickInput.value) : null;
    let ms;
    let rec = recSelect.value || null;
    if (parsedQuick) {
      ms = parsedQuick.remindAt;
      rec = rec || parsedQuick.recurrence;
    } else {
      const [y, m, d] = (dateInput.value || "").split("-").map(Number);
      const [hh, mm] = (timeInput.value || "09:00").split(":").map(Number);
      if (!y || !m || !d) return;
      ms = new Date(y, m - 1, d, hh || 0, mm || 0, 0, 0).getTime();
    }
    closeReminderPopover();
    onSave?.(ms, rec);
  };

  quickInput.addEventListener("keydown", (event) => {
    if (event.key === "Enter") {
      event.preventDefault();
      commit();
    } else if (event.key === "Escape") {
      event.preventDefault();
      closeReminderPopover();
    }
  });

  const presetBtn = (label, ms, rec = null) =>
    el("button", {
      type: "button",
      class: "reminder-preset-btn",
      text: label,
      onclick: () => {
        closeReminderPopover();
        onSave?.(ms, rec);
      },
    });

  const footerRight = [
    el("button", { type: "button", class: "btn btn-secondary btn-sm", text: "Annuler", onclick: closeReminderPopover }),
    el("button", { type: "button", class: "btn btn-primary btn-sm", text: "Valider", onclick: commit }),
  ];
  const footerLeft = [];
  if (allowRemove && onRemove) {
    footerLeft.push(
      el("button", {
        type: "button",
        class: "btn btn-danger btn-sm",
        text: "Retirer",
        onclick: () => {
          closeReminderPopover();
          onRemove();
        },
      }),
    );
  }
  if (allowEditRaw && onEditRaw) {
    footerLeft.push(
      el("button", {
        type: "button",
        class: "btn btn-secondary btn-sm",
        text: "Texte brut",
        onclick: () => {
          closeReminderPopover();
          onEditRaw();
        },
      }),
    );
  }

  pop.replaceChildren(
    el(
      "div",
      { class: "reminder-pop-head" },
      el("span", { class: "reminder-pop-title" }, icon("bell"), title),
      el("button", { type: "button", class: "icon-btn icon-btn-sm", "aria-label": "Fermer", onclick: closeReminderPopover }, icon("x")),
    ),
    el(
      "div",
      { class: "reminder-presets" },
      presetBtn("+15 min", presets.in15m),
      presetBtn("Dans 1 h", presets.in1h),
      presetBtn("Ce soir 18h", presets.tonight),
      presetBtn("Demain 9h", presets.tomorrowMorning),
      presetBtn("Lundi 9h", presets.nextMon),
      presetBtn("Quotidien 18h30", presets.dailyEvening, "daily"),
    ),
    el("div", { class: "reminder-pop-quick" }, quickInput, quickPreview),
    el(
      "div",
      { class: "reminder-pop-grid" },
      el("label", { class: "field-inline" }, el("span", { class: "field-label", text: "Date" }), dateInput),
      el("label", { class: "field-inline" }, el("span", { class: "field-label", text: "Heure" }), timeInput),
    ),
    el(
      "label",
      { class: "field-inline" },
      el("span", { class: "field-label", text: "Récurrence" }),
      el("span", { class: "select select-sm" }, recSelect, icon("chevron-down")),
    ),
    el(
      "div",
      { class: "reminder-pop-foot" },
      el("div", { class: "reminder-pop-foot-left" }, ...footerLeft),
      el("div", { class: "reminder-pop-foot-right" }, ...footerRight),
    ),
  );

  placeReminderPopover(pop, anchor);
  if (!document.body.classList.contains("is-mobile")) {
    requestAnimationFrame(() => quickInput.focus());
  }

  const onOutside = (event) => {
    if (!pop.contains(event.target) && (!anchor || !anchor.contains(event.target))) {
      closeReminderPopover();
    }
  };
  const onKey = (event) => {
    if (event.key === "Escape") closeReminderPopover();
  };
  setTimeout(() => {
    document.addEventListener("pointerdown", onOutside);
    document.addEventListener("keydown", onKey);
  }, 0);
  remState.popoverCleanup = () => {
    document.removeEventListener("pointerdown", onOutside);
    document.removeEventListener("keydown", onKey);
  };
}

export function openInlineTagMenu(ctx) {
  const parsed = parseSpec(ctx.inner);
  openReminderPicker({
    anchor: ctx.anchor,
    title: "Modifier le rappel",
    initialMs: parsed?.remindAt ?? null,
    initialRecurrence: parsed?.recurrence ?? null,
    allowRemove: true,
    allowEditRaw: true,
    onSave: (ms, rec) => ctx.replace(formatCanonicalTag(ms, rec)),
    onRemove: () => ctx.remove(),
    onEditRaw: () => ctx.editRaw(),
  });
}

export function openEditorInsertPicker(anchorPos) {
  const coords = editor?.view?.coordsAtPos?.(anchorPos);
  const virtualAnchor = coords
    ? { getBoundingClientRect: () => ({ left: coords.left, right: coords.right, top: coords.top, bottom: coords.bottom }) }
    : document.getElementById("remind-note");
  openReminderPicker({
    anchor: virtualAnchor,
    title: "Insérer un rappel",
    onSave: (ms, rec) => {
      editor?.insertText?.(`${formatCanonicalTag(ms, rec)} `, anchorPos);
    },
  });
}

export async function openNoteReminderPicker(anchor, note) {
  if (!note) return;
  const list = await call("reminders_for_item", { itemId: note.id }).catch(() => []);
  const existing = list.find((r) => r.source === "note") || null;
  openReminderPicker({
    anchor,
    title: existing ? "Modifier le rappel de la note" : "Rappel sur cette note",
    initialMs: existing?.remind_at ?? null,
    initialRecurrence: existing?.recurrence ?? null,
    allowRemove: Boolean(existing),
    onSave: async (ms, rec) => {
      await call("set_note_reminder", { itemId: note.id, remindAt: ms, recurrence: rec });
      toast("Rappel programmé", { icon: "bell", detail: formatReminderLabel(ms, rec).label });
      await refreshReminders();
    },
    onRemove: async () => {
      await call("clear_note_reminder", { itemId: note.id });
      toast("Rappel retiré");
      await refreshReminders();
    },
  });
}
