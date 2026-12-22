(() => {
  const REMINDER_TAG_RE = /@(?:rappel|remind|reminder)\(([^)\n]+)\)/gi;
  const RECURRENCE_LABELS = {
    daily: "Quotidien",
    weekdays: "Lun–Ven",
    weekly: "Hebdo",
    monthly: "Mensuel",
  };
  const WEEKDAYS_FR = {
    lundi: 1, lun: 1, monday: 1, mon: 1,
    mardi: 2, mar: 2, tuesday: 2, tue: 2,
    mercredi: 3, mer: 3, wednesday: 3, wed: 3,
    jeudi: 4, jeu: 4, thursday: 4, thu: 4,
    vendredi: 5, ven: 5, friday: 5, fri: 5,
    samedi: 6, sam: 6, saturday: 6, sat: 6,
    dimanche: 0, dim: 0, sunday: 0, sun: 0,
  };

  const remState = {
    items: [],
    collapsed: false,
    ritual: { enabled: true, time: "18:30", weekdays_only: false, last_fired_date: null },
    ritualBannerDismissed: false,
    popoverCleanup: null,
    homeHost: null,
    tasksHost: null,
    settingsRefs: null,
    listenersBound: false,
  };

  const pad = (n) => String(n).padStart(2, "0");

  function localDateKey(d = new Date()) {
    return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
  }

  function localTimeStr(d) {
    return `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  }

  function formatCanonicalTag(ms, recurrence = null) {
    const d = new Date(ms);
    const stamp = `${localDateKey(d)} ${localTimeStr(d)}`;
    return recurrence ? `@rappel(${stamp} | ${recurrence})` : `@rappel(${stamp})`;
  }

  function normalizeRecurrence(raw) {
    if (!raw) return null;
    const c = raw.trim().toLowerCase();
    if (["daily", "day", "quotidien", "quotidienne", "tous les jours", "chaque jour", "every day"].includes(c)) return "daily";
    if (["weekdays", "weekday", "lun-ven", "jours ouvrés", "jours ouvres", "semaine"].includes(c)) return "weekdays";
    if (["weekly", "week", "hebdo", "hebdomadaire", "chaque semaine", "every week"].includes(c)) return "weekly";
    if (["monthly", "month", "mensuel", "mensuelle", "chaque mois", "every month"].includes(c)) return "monthly";
    return null;
  }

  function parseTimeToken(raw) {
    if (!raw) return null;
    const t = raw.trim().toLowerCase().replace(/^[àa]\s*/, "");
    let m = /^(\d{1,2}):(\d{2})$/.exec(t);
    if (m) {
      const h = Number(m[1]), min = Number(m[2]);
      if (h >= 0 && h <= 23 && min >= 0 && min <= 59) return [h, min];
    }
    m = /^(\d{1,2})h(\d{2})?$/.exec(t);
    if (m) {
      const h = Number(m[1]), min = m[2] ? Number(m[2]) : 0;
      if (h >= 0 && h <= 23 && min >= 0 && min <= 59) return [h, min];
    }
    return null;
  }

  function nextWeekday(fromDate, targetJsDay, forceNext) {
    const d = new Date(fromDate.getFullYear(), fromDate.getMonth(), fromDate.getDate());
    let delta = (targetJsDay - d.getDay() + 7) % 7;
    if (delta === 0) delta = 7;
    else if (forceNext && delta < 7) delta = delta;
    d.setDate(d.getDate() + delta);
    return d;
  }

  /** Fast client-side parser mirroring brain_core::reminders::parse_reminder_spec. */
  function parseSpec(spec, now = new Date()) {
    const trimmed = (spec || "").trim();
    if (!trimmed) return null;

    let datePart = trimmed;
    let recurrence = null;
    if (trimmed.includes("|")) {
      const [left, right] = trimmed.split("|");
      datePart = left.trim();
      recurrence = normalizeRecurrence(right);
    }

    // 1. ISO YYYY-MM-DD [HH:MM | HHhMM]
    let m = /^(\d{4})-(\d{2})-(\d{2})(?:[T\s]+(\S+))?$/.exec(datePart);
    if (m) {
      const time = m[4] ? parseTimeToken(m[4]) : [9, 0];
      if (!time) return null;
      const d = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]), time[0], time[1], 0, 0);
      if (Number.isNaN(d.getTime())) return null;
      return { remindAt: d.getTime(), recurrence };
    }

    // 2. DD/MM[/YYYY] [HH:MM]
    m = /^(\d{1,2})\/(\d{1,2})(?:\/(\d{2,4}))?(?:\s+(\S+))?$/.exec(datePart);
    if (m) {
      const day = Number(m[1]), month = Number(m[2]);
      let year = m[3] ? Number(m[3]) : now.getFullYear();
      if (year < 100) year += 2000;
      const time = m[4] ? parseTimeToken(m[4]) : [9, 0];
      if (!time) return null;
      let d = new Date(year, month - 1, day, time[0], time[1], 0, 0);
      if (!m[3] && d.getTime() < now.getTime() - 86_400_000) {
        d = new Date(year + 1, month - 1, day, time[0], time[1], 0, 0);
      }
      if (Number.isNaN(d.getTime())) return null;
      return { remindAt: d.getTime(), recurrence };
    }

    // 3. Natural language
    const lower = datePart.toLowerCase();

    // Relative: "dans 15m", "dans 1h30", "in 2h"
    m = /^(?:dans|in)\s+(.+)$/.exec(lower);
    if (m) {
      const compact = m[1].replace(/\s+/g, "");
      let mins = null;
      const hm = /^(\d+)h(\d+)?(?:min|m|minutes?)?$/.exec(compact);
      if (hm) mins = Number(hm[1]) * 60 + (hm[2] ? Number(hm[2]) : 0);
      const mm = /^(\d+)(?:minutes?|min|m)$/.exec(compact);
      if (mm) mins = Number(mm[1]);
      const dm = /^(\d+)(?:jours?|days?|j|d)$/.exec(compact);
      if (dm) mins = Number(dm[1]) * 1440;
      if (mins && mins > 0) {
        return { remindAt: now.getTime() + mins * 60_000, recurrence };
      }
    }

    let rest = lower;
    for (const [prefix, rule] of [
      ["tous les jours", "daily"],
      ["chaque jour", "daily"],
      ["every day", "daily"],
      ["quotidien", "daily"],
      ["lun-ven", "weekdays"],
      ["jours ouvrés", "weekdays"],
      ["jours ouvres", "weekdays"],
      ["weekdays", "weekdays"],
      ["chaque semaine", "weekly"],
      ["every week", "weekly"],
      ["chaque mois", "monthly"],
      ["every month", "monthly"],
    ]) {
      if (rest.startsWith(prefix)) {
        recurrence = recurrence || rule;
        rest = rest.slice(prefix.length).trim();
        break;
      }
    }

    // "chaque lundi 9h"
    m = /^(?:chaque|every)\s+(\S+)(.*)$/.exec(rest);
    if (m && WEEKDAYS_FR[m[1]] !== undefined) {
      recurrence = recurrence || "weekly";
      const tokens = m[2].trim().split(/\s+/).filter(Boolean);
      const time = tokens.map(parseTimeToken).find(Boolean) || [9, 0];
      const d = nextWeekday(now, WEEKDAYS_FR[m[1]], false);
      d.setHours(time[0], time[1], 0, 0);
      return { remindAt: d.getTime(), recurrence };
    }

    const tokens = rest.split(/\s+/).filter(Boolean);
    const parsedTime = [...tokens].reverse().map(parseTimeToken).find(Boolean);

    if (recurrence && (!tokens.length || tokens.every((t) => parseTimeToken(t) || t === "à" || t === "a"))) {
      const time = parsedTime || [9, 0];
      const d = new Date(now.getFullYear(), now.getMonth(), now.getDate(), time[0], time[1], 0, 0);
      if (d.getTime() <= now.getTime()) d.setDate(d.getDate() + 1);
      if (recurrence === "weekdays") {
        while (d.getDay() === 0 || d.getDay() === 6) d.setDate(d.getDate() + 1);
      }
      return { remindAt: d.getTime(), recurrence };
    }

    if (rest.startsWith("ce soir") || rest.startsWith("tonight")) {
      const time = parsedTime || [18, 0];
      const d = new Date(now.getFullYear(), now.getMonth(), now.getDate(), time[0], time[1], 0, 0);
      return { remindAt: d.getTime(), recurrence };
    }

    if (/^(?:aujourd'hui|aujourdhui|auj|today)\b/.test(rest)) {
      const time = parsedTime || (rest.includes("soir") ? [18, 0] : [9, 0]);
      const d = new Date(now.getFullYear(), now.getMonth(), now.getDate(), time[0], time[1], 0, 0);
      return { remindAt: d.getTime(), recurrence };
    }

    if (/^(?:après-demain|apres-demain)\b/.test(rest)) {
      const time = parsedTime || [9, 0];
      const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 2, time[0], time[1], 0, 0);
      return { remindAt: d.getTime(), recurrence };
    }

    if (/^(?:demain|tomorrow)\b/.test(rest)) {
      const time = parsedTime || (rest.includes("soir") ? [18, 30] : rest.includes("midi") ? [12, 0] : [9, 0]);
      const d = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1, time[0], time[1], 0, 0);
      return { remindAt: d.getTime(), recurrence };
    }

    if (tokens.length && WEEKDAYS_FR[tokens[0]] !== undefined) {
      const time = parsedTime || (tokens.includes("soir") ? [18, 0] : [9, 0]);
      const d = nextWeekday(now, WEEKDAYS_FR[tokens[0]], tokens.includes("prochain"));
      d.setHours(time[0], time[1], 0, 0);
      return { remindAt: d.getTime(), recurrence };
    }

    if (tokens.length === 1 && parsedTime) {
      const d = new Date(now.getFullYear(), now.getMonth(), now.getDate(), parsedTime[0], parsedTime[1], 0, 0);
      if (d.getTime() <= now.getTime()) d.setDate(d.getDate() + 1);
      return { remindAt: d.getTime(), recurrence };
    }

    return null;
  }

  function presetTimestamps(now = new Date()) {
    const in15m = now.getTime() + 15 * 60_000;
    const in1h = now.getTime() + 60 * 60_000;

    const tonight = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 18, 0, 0, 0);
    if (tonight.getTime() <= now.getTime()) tonight.setHours(20, 0, 0, 0);
    if (tonight.getTime() <= now.getTime()) tonight.setDate(tonight.getDate() + 1);

    const tomorrowMorning = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1, 9, 0, 0, 0);
    const tomorrowEvening = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1, 18, 30, 0, 0);
    const nextMon = nextWeekday(now, 1, false);
    nextMon.setHours(9, 0, 0, 0);

    const dailyEvening = new Date(now.getFullYear(), now.getMonth(), now.getDate(), 18, 30, 0, 0);
    if (dailyEvening.getTime() <= now.getTime()) dailyEvening.setDate(dailyEvening.getDate() + 1);

    return {
      in15m,
      in1h,
      tonight: tonight.getTime(),
      tomorrowMorning: tomorrowMorning.getTime(),
      tomorrowEvening: tomorrowEvening.getTime(),
      nextMon: nextMon.getTime(),
      dailyEvening: dailyEvening.getTime(),
    };
  }

  function formatLabel(ms, recurrence = null, done = false) {
    const now = new Date();
    const d = new Date(ms);
    const todayKey = localDateKey(now);
    const tomorrow = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1);
    const tomorrowKey = localDateKey(tomorrow);
    const yesterday = new Date(now.getFullYear(), now.getMonth(), now.getDate() - 1);
    const yesterdayKey = localDateKey(yesterday);
    const targetKey = localDateKey(d);
    const hm = localTimeStr(d);
    const overdue = !done && ms <= now.getTime();

    let dayPart;
    if (targetKey === todayKey) dayPart = "Auj.";
    else if (targetKey === tomorrowKey) dayPart = "Demain";
    else if (targetKey === yesterdayKey) dayPart = "Hier";
    else {
      dayPart = new Intl.DateTimeFormat("fr", {
        weekday: "short",
        day: "numeric",
        month: "short",
      })
        .format(d)
        .replace(/\.$/, "");
    }

    const recSuffix = recurrence && RECURRENCE_LABELS[recurrence] ? ` · ${RECURRENCE_LABELS[recurrence]}` : "";
    const state = done ? "done" : overdue ? "overdue" : targetKey === todayKey ? "today" : "upcoming";
    const label = overdue && targetKey === todayKey ? `En retard · ${hm}${recSuffix}` : `${dayPart} · ${hm}${recSuffix}`;
    const full = new Intl.DateTimeFormat("fr", {
      weekday: "long",
      day: "numeric",
      month: "long",
      year: "numeric",
      hour: "2-digit",
      minute: "2-digit",
    }).format(d);
    return {
      label,
      tooltip: recurrence ? `${full} (${RECURRENCE_LABELS[recurrence] ?? recurrence})` : full,
      state,
      remindAt: ms,
      recurrence,
    };
  }

  function describeTag(inner, done = false) {
    const parsed = parseSpec(inner);
    if (!parsed) {
      return { label: inner, tooltip: inner, state: done ? "done" : "upcoming", remindAt: null, recurrence: null };
    }
    return formatLabel(parsed.remindAt, parsed.recurrence, done);
  }

  function stripTags(text) {
    return (text || "").replace(REMINDER_TAG_RE, "").replace(/\s{2,}/g, " ").trim();
  }

  function extractFirstTag(text) {
    REMINDER_TAG_RE.lastIndex = 0;
    const m = REMINDER_TAG_RE.exec(text || "");
    return m ? { raw: m[0], inner: m[1].trim() } : null;
  }

  /** Autocomplete options for CodeMirror when typing `@rappel...` or `@remind...`. */
  function completeQuery(raw) {
    const lower = (raw || "").trim().toLowerCase();
    const isPrefix = !lower || "rappel".startsWith(lower) || "remind".startsWith(lower) || "reminder".startsWith(lower);
    const exprMatch = /^(?:rappel|remind|reminder)\s+(.+)$/i.exec(raw || "");
    if (!isPrefix && !exprMatch) return [];

    const presets = presetTimestamps();
    const options = [];

    if (exprMatch) {
      const expr = exprMatch[1].trim();
      const parsed = parseSpec(expr);
      if (parsed) {
        const desc = formatLabel(parsed.remindAt, parsed.recurrence);
        const tag = formatCanonicalTag(parsed.remindAt, parsed.recurrence);
        options.push({
          label: `Rappel · ${desc.label}`,
          detail: tag,
          insert: tag,
        });
      }
    }

    const basePresets = [
      { label: "Rappel · Demain matin", detail: "09:00", insert: formatCanonicalTag(presets.tomorrowMorning) },
      { label: "Rappel · Ce soir", detail: localTimeStr(new Date(presets.tonight)), insert: formatCanonicalTag(presets.tonight) },
      { label: "Rappel · Dans 1 heure", detail: localTimeStr(new Date(presets.in1h)), insert: formatCanonicalTag(presets.in1h) },
      { label: "Rappel · Lundi prochain", detail: "09:00", insert: formatCanonicalTag(presets.nextMon) },
      { label: "Rappel · Tous les jours (18:30)", detail: "Quotidien", insert: formatCanonicalTag(presets.dailyEvening, "daily") },
      { label: "Rappel · Choisir une date…", detail: "@rappel", pick: true },
    ];

    if (!lower) {
      // Bare `@`: keep compact so connector mentions also fit nicely.
      return [basePresets[0], basePresets[2], basePresets[5]];
    }
    return [...options, ...basePresets];
  }

  /* Floating Reminder Picker Popover */

  function closePopover() {
    const pop = document.getElementById("reminder-popover");
    if (pop) pop.hidden = true;
    if (remState.popoverCleanup) {
      remState.popoverCleanup();
      remState.popoverCleanup = null;
    }
  }

  function placePopover(pop, anchor) {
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

  function openPicker({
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
    closePopover();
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
      quickPreview.textContent = `→ ${formatLabel(parsed.remindAt, parsed.recurrence || recSelect.value || null).label}`;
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
      closePopover();
      onSave?.(ms, rec);
    };

    quickInput.addEventListener("keydown", (event) => {
      if (event.key === "Enter") {
        event.preventDefault();
        commit();
      } else if (event.key === "Escape") {
        event.preventDefault();
        closePopover();
      }
    });

    const presetBtn = (label, ms, rec = null) =>
      el("button", {
        type: "button",
        class: "reminder-preset-btn",
        text: label,
        onclick: () => {
          closePopover();
          onSave?.(ms, rec);
        },
      });

    const footerRight = [
      el("button", { type: "button", class: "btn btn-secondary btn-sm", text: "Annuler", onclick: closePopover }),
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
            closePopover();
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
            closePopover();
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
        el("button", { type: "button", class: "icon-btn icon-btn-sm", "aria-label": "Fermer", onclick: closePopover }, icon("x")),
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

    placePopover(pop, anchor);
    if (!document.body.classList.contains("is-mobile")) {
      requestAnimationFrame(() => quickInput.focus());
    }

    const onOutside = (event) => {
      if (!pop.contains(event.target) && (!anchor || !anchor.contains(event.target))) {
        closePopover();
      }
    };
    const onKey = (event) => {
      if (event.key === "Escape") closePopover();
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

  function openInlineTagMenu(ctx) {
    const parsed = parseSpec(ctx.inner);
    openPicker({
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

  function openEditorInsertPicker(anchorPos) {
    const coords = editor?.view?.coordsAtPos?.(anchorPos);
    const virtualAnchor = coords
      ? { getBoundingClientRect: () => ({ left: coords.left, right: coords.right, top: coords.top, bottom: coords.bottom }) }
      : document.getElementById("remind-note");
    openPicker({
      anchor: virtualAnchor,
      title: "Insérer un rappel",
      onSave: (ms, rec) => {
        editor?.insertText?.(`${formatCanonicalTag(ms, rec)} `, anchorPos);
      },
    });
  }

  async function openNoteReminderPicker(anchor, note) {
    if (!note) return;
    const list = await call("reminders_for_item", { itemId: note.id }).catch(() => []);
    const existing = list.find((r) => r.source === "note") || null;
    openPicker({
      anchor,
      title: existing ? "Modifier le rappel de la note" : "Rappel sur cette note",
      initialMs: existing?.remind_at ?? null,
      initialRecurrence: existing?.recurrence ?? null,
      allowRemove: Boolean(existing),
      onSave: async (ms, rec) => {
        await call("set_note_reminder", { itemId: note.id, remindAt: ms, recurrence: rec });
        toast("Rappel programmé", { icon: "bell", detail: formatLabel(ms, rec).label });
        await refresh();
      },
      onRemove: async () => {
        await call("clear_note_reminder", { itemId: note.id });
        toast("Rappel retiré");
        await refresh();
      },
    });
  }

  /* Data loading & actions */

  async function refresh() {
    try {
      const [items, ritual] = await Promise.all([
        invoke("list_reminders", { includeDone: false }),
        invoke("get_daily_ritual").catch(() => remState.ritual),
      ]);
      remState.items = Array.isArray(items) ? items : [];
      if (ritual) remState.ritual = ritual;
    } catch {
      remState.items = [];
    }
    updateSidebarBadge();
    if (state.view === "home" && remState.homeHost) renderHomeStripDom();
    if (state.view === "tasks" && remState.tasksHost) renderTasksSectionDom();
    if (state.view === "note" && state.note) {
      updateNoteBell(state.note);
      renderInspector();
    }
  }

  function updateSidebarBadge() {
    const now = Date.now();
    const overdueCount = remState.items.filter((r) => r.remind_at <= now).length;
    const navTasks = document.getElementById("nav-tasks");
    if (navTasks) navTasks.classList.toggle("has-overdue", overdueCount > 0);
  }

  async function completeReminder(rem) {
    const updated = await call("complete_reminder", { id: rem.id });
    if (rem.recurrence && updated) {
      toast("Rappel fait", { detail: `Prochain : ${formatLabel(updated.remind_at, updated.recurrence).label}` });
    } else {
      toast("Rappel marqué comme fait");
    }
    await refreshBoards();
    if (state.view === "note" && state.note?.id === rem.item_id) {
      await openNote(rem.item_id);
    } else if (state.view !== "note") {
      renderFeed();
    }
    await refresh();
  }

  async function snoozeReminder(rem, newMs) {
    await call("snooze_reminder", { id: rem.id, remindAt: newMs });
    toast("Rappel reporté", { icon: "clock", detail: formatLabel(newMs, rem.recurrence).label });
    await refreshBoards();
    if (state.view === "note" && state.note?.id === rem.item_id) {
      await openNote(rem.item_id);
    } else if (state.view !== "note") {
      renderFeed();
    }
    await refresh();
  }

  async function dismissReminder(rem) {
    await call("dismiss_reminder", { id: rem.id });
    toast("Rappel ignoré");
    await refresh();
    if (state.view === "tasks") renderFeed();
  }

  function openSnoozeMenu(anchor, rem) {
    const presets = presetTimestamps();
    openPicker({
      anchor,
      title: "Reporter le rappel",
      initialMs: presets.in1h,
      initialRecurrence: rem.recurrence,
      onSave: (ms) => snoozeReminder(rem, ms),
    });
  }

  async function jumpToReminder(rem) {
    await openNote(rem.item_id, { lineIndex: rem.line_index });
  }

  /* Daily Planning Ritual ("Préparer demain") */

  function isEveningRitualSuggested() {
    if (remState.ritualBannerDismissed || !remState.ritual?.enabled) return false;
    const now = new Date();
    if (remState.ritual.weekdays_only && (now.getDay() === 0 || now.getDay() === 6)) return false;
    const [hh, mm] = (remState.ritual.time || "18:30").split(":").map(Number);
    const nowMin = now.getHours() * 60 + now.getMinutes();
    const targetMin = (hh || 18) * 60 + (mm || 30);
    return nowMin >= targetMin;
  }

  async function prepareTomorrow({ carryOver = true } = {}) {
    await flushSave();
    const today = new Date();
    const tomorrow = new Date(today.getFullYear(), today.getMonth(), today.getDate() + 1);
    const res = await call("prepare_tomorrow", {
      fromDate: localDateKey(today),
      toDate: localDateKey(tomorrow),
      toTitle: dailyTitle(tomorrow),
      carryOver,
    });
    remState.ritualBannerDismissed = true;
    await refreshBoards();
    await openNote(res.item.id);
    if (res.carried_count > 0) {
      toast(
        `${res.carried_count} tâche${res.carried_count > 1 ? "s" : ""} reportée${res.carried_count > 1 ? "s" : ""} sur demain`,
      );
    } else {
      toast("Note de demain prête");
    }
    await refresh();
  }

  async function renderDailyBanner(container, note) {
    if (!container) return;
    if (!note || !note.daily_date) {
      container.hidden = true;
      container.replaceChildren();
      return;
    }
    const today = new Date();
    const tomorrow = new Date(today.getFullYear(), today.getMonth(), today.getDate() + 1);
    const todayKey = localDateKey(today);
    const tomorrowKey = localDateKey(tomorrow);

    if (note.daily_date === tomorrowKey) {
      const openToday = await invoke("daily_carry_over_preview", { fromDate: todayKey }).catch(() => []);
      const missing = (openToday || []).filter((line) => !note.body.includes(line));
      if (!missing.length) {
        container.hidden = true;
        container.replaceChildren();
        return;
      }
      container.hidden = false;
      container.replaceChildren(
        el("div", { class: "daily-carry-text" }, icon("sunrise"), el("span", { text: `${missing.length} tâche${missing.length > 1 ? "s" : ""} non terminée${missing.length > 1 ? "s" : ""} aujourd'hui` })),
        el(
          "div",
          { class: "daily-carry-actions" },
          el("button", {
            type: "button",
            class: "btn btn-secondary btn-sm",
            text: "Reporter sur demain",
            onclick: () => prepareTomorrow({ carryOver: true }),
          }),
          el("button", {
            type: "button",
            class: "btn btn-secondary btn-sm",
            onclick: () => {
              window.BrainChat?.open({
                agent: "coach",
                prompt: "Aide-moi à prioriser mes tâches restantes d'aujourd'hui pour préparer ma journée de demain.",
              });
            },
          }, icon("sparkles"), el("span", { text: "Prioriser" })),
        ),
      );
      return;
    }

    container.hidden = true;
    container.replaceChildren();
  }

  /* Home Strip */

  function reminderRowNode(rem) {
    const info = formatLabel(rem.remind_at, rem.recurrence, false);
    return el(
      "li",
      { class: `reminder-row is-${info.state}` },
      el(
        "button",
        {
          type: "button",
          class: "reminder-main",
          onclick: () => jumpToReminder(rem),
        },
        el("span", { class: `reminder-dot is-${info.state}` }),
        el("span", { class: "reminder-text", text: rem.source === "note" ? rem.item_title || UNTITLED : rem.line_text }),
        rem.source === "inline" && rem.item_title
          ? el("span", { class: "chip chip-quiet", text: rem.item_title })
          : null,
      ),
      el("span", { class: `reminder-time is-${info.state}`, title: info.tooltip }, icon(rem.recurrence ? "repeat" : "bell"), el("span", { text: info.label })),
      el(
        "div",
        { class: "reminder-actions" },
        el("button", {
          type: "button",
          class: "btn btn-secondary btn-sm",
          title: "Marquer comme fait",
          onclick: () => completeReminder(rem),
        }, icon("check"), el("span", { text: "Fait" })),
        el("button", {
          type: "button",
          class: "icon-btn icon-btn-sm",
          title: "Reporter",
          "aria-label": "Reporter",
          onclick: (e) => openSnoozeMenu(e.currentTarget, rem),
        }, icon("clock")),
        el("button", {
          type: "button",
          class: "icon-btn icon-btn-sm",
          title: "Ignorer",
          "aria-label": "Ignorer",
          onclick: () => dismissReminder(rem),
        }, icon("x")),
      ),
    );
  }

  function renderHomeStripDom() {
    const host = remState.homeHost;
    if (!host) return;

    const endOfToday = new Date();
    endOfToday.setHours(23, 59, 59, 999);
    const dueOrToday = remState.items.filter((r) => r.remind_at <= endOfToday.getTime());
    const showRitual = isEveningRitualSuggested();

    if (!dueOrToday.length && !showRitual) {
      host.hidden = true;
      host.replaceChildren();
      return;
    }

    host.hidden = false;
    const children = [];

    if (showRitual) {
      children.push(
        el(
          "div",
          { class: "ritual-card" },
          el(
            "div",
            { class: "ritual-card-info" },
            icon("sunrise"),
            el(
              "div",
              {},
              el("div", { class: "ritual-card-title", text: "Préparer ta journée de demain" }),
              el("div", { class: "ritual-card-sub", text: "Ouvre la note de demain et reporte tes tâches non terminées en un clic." }),
            ),
          ),
          el(
            "div",
            { class: "ritual-card-actions" },
            el("button", {
              type: "button",
              class: "btn btn-primary btn-sm",
              text: "Préparer demain",
              onclick: () => prepareTomorrow({ carryOver: true }),
            }),
            el("button", {
              type: "button",
              class: "icon-btn icon-btn-sm",
              "aria-label": "Masquer pour ce soir",
              title: "Masquer pour ce soir",
              onclick: () => {
                remState.ritualBannerDismissed = true;
                renderHomeStripDom();
              },
            }, icon("x")),
          ),
        ),
      );
    }

    if (dueOrToday.length) {
      const overdueCount = dueOrToday.filter((r) => r.remind_at <= Date.now()).length;
      const strip = el(
        "div",
        { class: "review-strip" },
        el(
          "div",
          { class: "review-head" },
          el(
            "button",
            {
              type: "button",
              class: "review-toggle",
              "aria-expanded": String(!remState.collapsed),
              onclick: () => {
                remState.collapsed = !remState.collapsed;
                renderHomeStripDom();
              },
            },
            icon(remState.collapsed ? "chevron-right" : "chevron-down"),
            icon("bell"),
            el("span", { class: "review-title", text: "Rappels" }),
            el("span", {
              class: overdueCount > 0 ? "review-count tabular is-overdue" : "review-count tabular",
              text: String(dueOrToday.length),
            }),
          ),
          el("span", {
            class: "review-subtitle",
            text: overdueCount > 0 ? `${overdueCount} en retard` : "Prévus aujourd'hui",
          }),
        ),
      );

      if (!remState.collapsed) {
        strip.append(el("ul", { class: "reminder-list" }, ...dueOrToday.map(reminderRowNode)));
      }
      children.push(strip);
    }

    host.replaceChildren(...children);
  }

  async function renderHomeStrip(container) {
    remState.homeHost = container;
    await refresh();
    renderHomeStripDom();
  }

  /* Tasks View Scheduled Section */

  function renderTasksSectionDom() {
    const host = remState.tasksHost;
    if (!host) return;
    if (!remState.items.length) {
      host.hidden = true;
      host.replaceChildren();
      return;
    }

    const now = Date.now();
    const endOfToday = new Date();
    endOfToday.setHours(23, 59, 59, 999);
    const todayEnd = endOfToday.getTime();

    const overdue = remState.items.filter((r) => r.remind_at <= now);
    const today = remState.items.filter((r) => r.remind_at > now && r.remind_at <= todayEnd);
    const upcoming = remState.items.filter((r) => r.remind_at > todayEnd);

    const groups = [
      { label: "En retard", items: overdue, cls: "is-overdue" },
      { label: "Aujourd'hui", items: today, cls: "is-today" },
      { label: "À venir", items: upcoming, cls: "is-upcoming" },
    ].filter((g) => g.items.length);

    host.hidden = false;
    host.replaceChildren(
      el(
        "div",
        { class: "tasks-scheduled-head" },
        el("h2", { class: "tasks-scheduled-title" }, icon("bell"), "Rappels planifiés"),
        el("button", {
          type: "button",
          class: "btn btn-secondary btn-sm",
          onclick: () => prepareTomorrow({ carryOver: true }),
        }, icon("sunrise"), el("span", { text: "Préparer demain" })),
      ),
      ...groups.map((g) =>
        el(
          "div",
          { class: "tasks-scheduled-group" },
          el("div", { class: `tasks-scheduled-label ${g.cls}`, text: `${g.label} (${g.items.length})` }),
          el("ul", { class: "reminder-list" }, ...g.items.map(reminderRowNode)),
        ),
      ),
    );
  }

  function renderTasksSection(container) {
    remState.tasksHost = container;
    renderTasksSectionDom();
    return remState.items.length;
  }

  /* Note Chrome & Inspector */

  function updateNoteBell(note) {
    const btn = document.getElementById("remind-note");
    if (!btn || !note) return;
    const noteRem = remState.items.find((r) => r.item_id === note.id && r.source === "note");
    btn.classList.toggle("is-active", Boolean(noteRem));
    btn.title = noteRem
      ? `Rappel · ${formatLabel(noteRem.remind_at, noteRem.recurrence).label}`
      : "Programmer un rappel sur cette note";

    const prepBtn = document.getElementById("prepare-tomorrow-btn");
    if (prepBtn) {
      prepBtn.hidden = note.daily_date !== localDateKey(new Date());
    }
  }

  function buildInspectorSection(note) {
    const noteRems = remState.items.filter((r) => r.item_id === note.id);
    const noteRem = noteRems.find((r) => r.source === "note");
    const inlineRems = noteRems.filter((r) => r.source === "inline");

    const propBtn = el("button", {
      type: "button",
      class: "prop-value",
      text: noteRem ? formatLabel(noteRem.remind_at, noteRem.recurrence).label : "Aucun",
      onclick: (e) => openNoteReminderPicker(e.currentTarget, note),
    });

    const section = el(
      "section",
      {},
      el("h2", { class: "inspector-title" }, icon("bell"), "Rappels"),
      el("div", { class: "prop-row" }, el("span", { class: "prop-label", text: "Sur la note" }), propBtn),
      ...(inlineRems.length
        ? inlineRems.map((r) => {
            const info = formatLabel(r.remind_at, r.recurrence);
            return el(
              "div",
              { class: "inspector-reminder-row" },
              el(
                "button",
                {
                  type: "button",
                  class: "inspector-reminder-link",
                  onclick: () => editor?.scrollToLine?.(r.line_index ?? 0),
                },
                el("span", { class: "inspector-reminder-text", text: r.line_text }),
                el("span", { class: `reminder-time is-${info.state}`, text: info.label }),
              ),
            );
          })
        : [el("p", { class: "sidebar-hint", text: "Tape @rappel ou /rappel dans la note pour poser un rappel sur une tâche." })]),
    );
    return section;
  }

  /* Settings UI */

  async function renderSettings(container) {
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

  async function saveSettings() {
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
    if (state.view === "home") renderHomeStripDom();
  }

  /** Shows what the user tapped in the iOS notification center. */
  async function openAlert() {
    if (state.platform?.os !== "ios") return;
    const alert = await invoke("take_opened_alert").catch(() => null);
    if (!alert) return;
    if (alert.item_id) await openNote(alert.item_id, { lineIndex: alert.line_index });
    else await prepareTomorrow({ carryOver: true });
  }

  /* Real-time Tauri Event Listeners */

  function bindEvents() {
    if (remState.listenersBound) return;
    remState.listenersBound = true;
    const listen = window.__TAURI__?.event?.listen;
    if (!listen) return;

    listen("reminder-fired", async ({ payload }) => {
      await refresh();
      // iOS already shows its own banner, and missed reminders are listed on the home view.
      if (!payload || state.platform?.mobile) return;
      const text = payload.source === "note" ? payload.item_title || UNTITLED : payload.line_text;
      toast(text, {
        icon: "bell",
        detail: "Rappel",
        action: "Ouvrir",
        onAction: () => jumpToReminder(payload),
        sticky: true,
      });
    });

    listen("daily-ritual-due", async ({ payload }) => {
      remState.ritualBannerDismissed = false;
      await refresh();
      if (state.platform?.mobile) return;
      const count = payload?.open_tasks_count ?? 0;
      const msg = count > 0
        ? `${count} tâche${count > 1 ? "s" : ""} restante${count > 1 ? "s" : ""} aujourd'hui`
        : null;
      toast("Préparer demain", {
        icon: "sunrise",
        detail: msg,
        action: "Préparer",
        onAction: () => prepareTomorrow({ carryOver: true }),
        sticky: true,
      });
    });

    listen("reminders-changed", async () => {
      await onExternalChange();
      await refresh();
    });

    listen("alert-opened", openAlert);

    listen("tray-action", async ({ payload }) => {
      if (payload === "today") await openDaily();
      else if (payload === "prepare-tomorrow") await prepareTomorrow({ carryOver: true });
    });
  }

  window.BrainReminders = {
    openAlert,
    describeTag,
    formatLabel,
    formatCanonicalTag,
    stripTags,
    extractFirstTag,
    completeQuery,
    openInlineTagMenu,
    openEditorInsertPicker,
    openNoteReminderPicker,
    openPicker,
    closePopover,
    refresh,
    renderHomeStrip,
    renderTasksSection,
    renderDailyBanner,
    updateNoteBell,
    buildInspectorSection,
    prepareTomorrow,
    renderSettings,
    saveSettings,
    bindEvents,
  };
})();
