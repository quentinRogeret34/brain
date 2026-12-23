/* Home page: today's agenda and the notes worth rereading today. */
(() => {
  const MAX_LATE = 3;
  const MAX_TASKS = 5;
  const MAX_USEFUL = 3;
  const MAX_RECENT = 4;
  const MAX_PINNED = 2;
  const PHONE_ROWS = 2;
  const REASON_ICONS = { link: "link", near: "sparkles", review: "restore" };

  const home = {
    day: null,
    renderedOn: null,
    unfolded: false,
    memoryRun: 0,
  };

  const todayKey = () => dateKey(new Date());
  const timeOf = (ms) => new Date(ms).toTimeString().slice(0, 5);
  const plural = (count, word) => `${count} ${word}${count > 1 ? "s" : ""}`;
  const capitalize = (text) => text.charAt(0).toUpperCase() + text.slice(1);
  const longDate = (date) => capitalize(new Intl.DateTimeFormat("fr", { weekday: "long", day: "numeric", month: "long" }).format(date));
  const isPhone = () => window.innerWidth <= 768;
  const reminders = () => window.BrainReminders.agenda().items;
  const dailyOf = (key) => state.allItems.find((item) => item.daily_date === key) ?? null;
  const byEdit = (a, b) => b.updated_at - a.updated_at;

  function shortDate(ms) {
    const date = new Date(ms);
    const year = date.getFullYear() === new Date().getFullYear() ? undefined : "numeric";
    return new Intl.DateTimeFormat("fr", { day: "numeric", month: "short", year }).format(date);
  }

  const isYesterday = (ms) => dateKey(new Date(ms)) === dateKey(addDays(new Date(), -1));

  function shortAgo(ms) {
    if (dateKey(new Date(ms)) !== todayKey()) return isYesterday(ms) ? "hier" : shortDate(ms);
    const minutes = Math.floor((Date.now() - ms) / 60000);
    if (minutes < 1) return "à l'instant";
    return minutes < 60 ? `${minutes} min` : `${Math.floor(minutes / 60)} h`;
  }

  function sourceName(item) {
    if (item?.daily_date === todayKey()) return "Note du jour";
    return item?.title || UNTITLED;
  }

  const link = (text, onclick) => el("button", { type: "button", class: "home-link", text, onclick });

  /* Today */

  function dayRow({ time, title, late, mark, text, source, onOpen, action }) {
    return el(
      "li",
      { class: late ? "day-row is-late" : "day-row" },
      time && el("span", { class: "day-time", text: time, title }),
      mark,
      el("button", { type: "button", class: "day-main", onclick: onOpen }, el("span", { class: "day-text", text }), el("span", { class: "day-source", text: source })),
      action,
    );
  }

  function doneBox(text, onDone) {
    const box = el("input", { type: "checkbox", "aria-label": `Fait : ${text}` });
    box.addEventListener("change", async () => {
      box.disabled = true;
      try {
        await onDone();
      } catch {
        box.disabled = false;
        box.checked = false;
      }
    });
    return el("label", { class: "day-mark" }, box);
  }

  function reminderRow(rem) {
    const { completeReminder, formatLabel, jumpToReminder, openSnoozeMenu } = window.BrainReminders;
    const late = rem.remind_at <= Date.now();
    const onNote = rem.source === "note";
    const text = (onNote ? rem.item_title : rem.line_text) || UNTITLED;
    const today = dateKey(new Date(rem.remind_at)) === todayKey();
    let time = timeOf(rem.remind_at);
    if (late && !today && !home.day) time = isYesterday(rem.remind_at) ? `Hier ${time}` : shortDate(rem.remind_at);
    return dayRow({
      time,
      title: formatLabel(rem.remind_at, rem.recurrence).tooltip,
      late,
      mark: doneBox(text, () => completeReminder(rem)),
      text,
      source: onNote ? "Rappel sur la note" : sourceName(state.allItems.find((item) => item.id === rem.item_id)),
      onOpen: () => jumpToReminder(rem),
      action: el(
        "button",
        { type: "button", class: "icon-btn day-snooze", title: "Reporter", "aria-label": `Reporter : ${text}`, onclick: (event) => openSnoozeMenu(event.currentTarget, rem) },
        icon("clock"),
      ),
    });
  }

  /** The evening ritual, at its time of the day. */
  function ritual() {
    const { ritual: config } = window.BrainReminders.agenda();
    const now = new Date();
    if (!config?.enabled || (config.weekdays_only && [0, 6].includes(now.getDay()))) return null;
    const [hours, minutes] = config.time.split(":").map(Number);
    const at = new Date(now.getFullYear(), now.getMonth(), now.getDate(), hours, minutes).getTime();
    const tomorrow = addDays(now, 1);
    const next = dailyOf(dateKey(tomorrow));
    const open = (dailyOf(todayKey())?.body ?? "").split("\n").filter((line) => TASK_LINE.exec(line)?.[2] === " ");
    const left = open.filter((line) => !next?.body.includes(line.trim())).length;
    const ready = Boolean(next) && !left;
    const onOpen = () => (ready ? openDaily(tomorrow) : window.BrainReminders.prepareTomorrow({ carryOver: true }));
    const node = dayRow({
      time: config.time,
      mark: el("span", { class: "day-mark" }, icon("sunrise")),
      text: "Préparer demain",
      source: left ? `${plural(left, "tâche")} à reporter` : ready ? "Note de demain prête" : "Rien à reporter",
      onOpen,
      action: el("button", { type: "button", class: "btn btn-secondary btn-sm", text: ready ? "Ouvrir" : "Préparer", "aria-label": ready ? "Ouvrir la note de demain" : "Préparer demain", onclick: onOpen }),
    });
    return { at, node };
  }

  /** Open tasks without a date, today's note first. */
  function openTasks() {
    const today = todayKey();
    const seen = new Set();
    return collectTasks(false)
      .filter(({ item }) => !["done", "dropped"].includes(item.status) && !(item.daily_date > today))
      .sort((a, b) => (b.item.daily_date === today) - (a.item.daily_date === today))
      .flatMap(({ item, tasks }) => {
        const lines = item.body.split("\n");
        return tasks.filter(({ index }) => !window.BrainReminders.extractFirstTag(lines[index])).map((task) => ({ item, task }));
      })
      // "Préparer demain" copies the open tasks of a day into the next one.
      .filter(({ task }) => !seen.has(task.text) && seen.add(task.text));
  }

  function todayRows() {
    const now = Date.now();
    const midnight = addDays(new Date(), 1).getTime();
    const due = reminders()
      .filter((rem) => rem.remind_at < midnight)
      .sort((a, b) => a.remind_at - b.remind_at);
    const late = due.filter((rem) => rem.remind_at <= now);
    const row = (rem) => ({ at: rem.remind_at, node: reminderRow(rem) });
    const before = late.slice(-MAX_LATE).map(row);
    const after = due.filter((rem) => rem.remind_at > now).map(row);
    const evening = ritual();
    if (evening) (evening.at <= now ? before : after).push(evening);
    const nodes = (rows) => rows.sort((a, b) => a.at - b.at).map(({ node }) => node);

    const tasks = openTasks();
    let undated = tasks.slice(0, MAX_TASKS).map(({ item, task }) =>
      dayRow({
        mark: doneBox(task.text, () => toggleTaskLine(item, task.index)),
        text: task.text,
        source: sourceName(item),
        onOpen: () => openNote(item.id, { lineIndex: task.index }),
      }),
    );

    let next = nodes(after);
    const total = next.length + undated.length;
    const folded = isPhone() && !home.unfolded && total > PHONE_ROWS + 1 ? total - PHONE_ROWS : 0;
    if (folded) {
      next = next.slice(0, PHONE_ROWS);
      undated = undated.slice(0, PHONE_ROWS - next.length);
    }

    const time = timeOf(now);
    const list = el(
      "ul",
      { class: "day-list" },
      ...nodes(before),
      el("li", { class: "day-now", "aria-label": `Maintenant, ${time}` }, el("span", { class: "day-time", text: time }), el("span", { class: "day-line" })),
      ...next,
    );
    const hiddenLate = late.length - MAX_LATE;
    const hiddenTasks = tasks.length - undated.length;
    return [
      hiddenLate > 0 && link(`${plural(hiddenLate, "autre")} en retard`, () => go("tasks")),
      list,
      undated.length > 0 && el("h2", { class: "home-label day-tasks-title", text: "Tâches" }),
      undated.length > 0 && el("ul", { class: "day-list day-tasks" }, ...undated),
      !due.length &&
        !tasks.length &&
        el("p", { class: "home-hint", text: `Rien de prévu. ${state.platform?.mobile ? "Touche" : "Clique sur"} le micro pour dicter un rappel.` }),
      folded > 0 &&
        el(
          "button",
          {
            type: "button",
            class: "home-link day-unfold",
            onclick: () => {
              home.unfolded = true;
              renderDay();
            },
          },
          el("span", { text: `${plural(folded, "autre")} aujourd'hui` }),
          icon("chevron-down"),
        ),
      !folded && hiddenTasks > 0 && link(`${plural(hiddenTasks, "autre")} ${hiddenTasks > 1 ? "tâches" : "tâche"}`, () => go("tasks")),
    ];
  }

  /* Another day */

  const dayOfNote = (item) => item.daily_date ?? dateKey(new Date(item.created_at));

  function otherDayRows(key) {
    const date = parseKey(key);
    const due = reminders()
      .filter((rem) => dateKey(new Date(rem.remind_at)) === key)
      .sort((a, b) => a.remind_at - b.remind_at);
    const notes = state.allItems.filter((item) => dayOfNote(item) === key).sort((a, b) => Boolean(b.daily_date) - Boolean(a.daily_date));
    return [
      el("div", { class: "home-label-row" }, el("h2", { class: "home-label", text: longDate(date) }), link("Aujourd'hui", () => selectDay(null))),
      due.length > 0 && el("ul", { class: "day-list" }, ...due.map(reminderRow)),
      notes.length > 0 && el("ul", { class: "memory-list" }, ...notes.map(memoryRow)),
      !due.length && !notes.length && el("p", { class: "home-hint", text: key < todayKey() ? "Rien d'écrit ce jour-là." : "Rien de prévu ce jour-là." }),
      !dailyOf(key) && el("button", { type: "button", class: "btn btn-secondary btn-sm", text: "Créer la note de ce jour", onclick: () => openDaily(date) }),
    ];
  }

  function selectDay(key) {
    home.day = key === todayKey() ? null : key;
    renderDay();
    $("#home-day [aria-pressed='true']")?.focus();
  }

  function weekStrip(key) {
    const selected = parseKey(key);
    const monday = addDays(selected, -((selected.getDay() + 6) % 7));
    const today = todayKey();
    const now = Date.now();
    const noteDays = new Set(state.allItems.map(dayOfNote));
    const count = (day, late) => reminders().filter((rem) => rem.remind_at <= now === late && dateKey(new Date(rem.remind_at)) === day).length;
    const weekday = new Intl.DateTimeFormat("fr", { weekday: "short" });
    const move = (days, label, name) =>
      el("button", { type: "button", class: "icon-btn", title: label, "aria-label": label, onclick: () => selectDay(dateKey(addDays(selected, days))) }, icon(name));
    return el(
      "div",
      { class: "week", role: "group", "aria-label": "Semaine" },
      move(-7, "Semaine précédente", "chevron-left"),
      ...Array.from({ length: 7 }, (_, index) => {
        const date = addDays(monday, index);
        const day = dateKey(date);
        const late = count(day, true);
        const ahead = count(day, false);
        const marks = [noteDays.has(day) && ["note", "note écrite"], ahead > 0 && ["ahead", plural(ahead, "rappel")], late > 0 && ["late", `${plural(late, "rappel")} en retard`]].filter(Boolean);
        return el(
          "button",
          {
            type: "button",
            class: "week-day",
            "aria-label": [longDate(date), ...marks.map(([, label]) => label)].join(", "),
            "aria-pressed": String(day === key),
            "aria-current": day === today && "date",
            onclick: () => selectDay(day),
          },
          el("span", { class: "week-name", text: weekday.format(date) }),
          el("span", { class: "week-number", text: date.getDate() }),
          el("span", { class: "week-marks" }, ...marks.map(([name]) => el("span", { class: `week-mark is-${name}` }))),
        );
      }),
      move(7, "Semaine suivante", "chevron-right"),
    );
  }

  function renderDay() {
    if (state.view !== "home" || !state.allItems.length) return;
    home.renderedOn = todayKey();
    const key = home.day ?? home.renderedOn;
    $("#home-day").replaceChildren(...[weekStrip(key), ...(home.day ? otherDayRows(key) : todayRows())].filter(Boolean));
  }

  /* Memory */

  function memoryRow(item) {
    const board = boardName(item.board_id);
    return el(
      "li",
      { "data-id": item.id },
      el(
        "button",
        { type: "button", class: item.pinned_at ? "memory-row is-pinned" : "memory-row", onclick: (event) => openNote(item.id, { newTab: event.metaKey || event.ctrlKey }) },
        icon(item.pinned_at ? "pin" : "file-text"),
        el("span", { class: "memory-title", text: item.title || UNTITLED }),
        board && el("span", { class: "memory-board", text: board }),
        el("span", { class: "memory-ago", text: shortAgo(item.updated_at) }),
      ),
    );
  }

  /** Notes cited today, notes close in meaning to what is worked on, and notes to review, in turn. */
  async function usefulNotes() {
    const daily = dailyOf(todayKey());
    const midnight = addDays(new Date(), 1).getTime();
    const latest = state.allItems.filter((item) => !item.daily_date).sort(byEdit)[0];
    const sources = [...new Set([daily?.id, ...reminders().filter((rem) => rem.remind_at < midnight).map((rem) => rem.item_id), latest?.id])]
      .map((id) => state.allItems.find((item) => item.id === id))
      .filter(Boolean)
      .slice(0, 3);
    const [due, ...near] = await Promise.all([
      invoke("due_for_review", { limit: MAX_USEFUL }).catch(() => []),
      ...sources.map(({ id }) => invoke("related", { id }).catch(() => [])),
    ]);
    const groups = [
      [...(daily?.body ?? "").matchAll(NOTE_LINK)].map((match) => ({ item: findByTitle(match[1]), kind: "link", reason: "Citée dans ta note du jour" })),
      near
        .flatMap((list, index) =>
          list
            .filter(({ item, score }) => score >= HEADS_MIN_SCORE && !sources.some(({ id }) => id === item.id))
            .map(({ item, score }) => ({
              item,
              score,
              kind: "near",
              reason: sources[index] === daily ? "Proche de ta note du jour" : `Proche de « ${sourceName(sources[index])} »`,
            })),
        )
        .sort((a, b) => b.score - a.score),
      due.map((item) => ({ item, kind: "review", reason: `À revoir, vue ${ago(item.updated_at)}` })),
    ].map((group) => group.filter(({ item }) => item && !item.daily_date));
    const picked = [];
    while (picked.length < MAX_USEFUL && groups.some((group) => group.length)) {
      for (const group of groups) {
        const candidate = group.shift();
        if (candidate && picked.length < MAX_USEFUL && !picked.some(({ item }) => item.id === candidate.item.id)) picked.push(candidate);
      }
    }
    return picked;
  }

  function usefulRow({ item, kind, reason }) {
    const text = entryPreview(item);
    return el(
      "li",
      {},
      el(
        "button",
        { type: "button", class: "passage", onclick: (event) => openNote(item.id, { newTab: event.metaKey || event.ctrlKey }) },
        el("span", { class: "passage-title", text: item.title || UNTITLED }),
        el("span", { class: `passage-reason is-${kind}` }, icon(REASON_ICONS[kind]), el("span", { text: reason })),
        text && el("span", { class: "passage-text", text }),
      ),
      kind === "review" && window.BrainSync?.reviewActions(item, renderMemory),
    );
  }

  function recentNotes(shown) {
    const notes = state.allItems.filter((item) => item.daily_date !== todayKey() && !shown.includes(item.id)).sort(byEdit);
    const pinned = notes.filter((item) => item.pinned_at).slice(0, MAX_PINNED);
    return [...pinned, ...notes.filter((item) => !pinned.includes(item))].slice(0, MAX_RECENT);
  }

  async function renderMemory() {
    const run = ++home.memoryRun;
    const useful = await usefulNotes();
    if (run !== home.memoryRun || state.view !== "home") return;
    const recent = recentNotes(useful.map(({ item }) => item.id));
    $("#home-memory").replaceChildren(
      ...[
        useful.length > 0 && el("h2", { class: "home-title", text: "Utile aujourd'hui" }),
        useful.length > 0 && el("ul", { class: "passages" }, ...useful.map(usefulRow)),
        el("div", { class: "home-label-row" }, el("h2", { class: "home-label", text: "Reprendre" }), link("Toutes les notes", () => go("all"))),
        el("ul", { class: "memory-list" }, ...recent.map(memoryRow)),
      ].filter(Boolean),
    );
  }

  setInterval(() => {
    if (state.view !== "home" || document.hidden) return;
    if (home.renderedOn !== todayKey()) renderFeed();
    else if (!$("#home-day").contains(document.activeElement)) renderDay();
  }, 30000);

  window.BrainHome = {
    render() {
      $("#home-columns").hidden = !state.allItems.length;
      renderDay();
      if (state.allItems.length) renderMemory();
      window.BrainReminders.refresh();
    },
    renderDay,
    reset() {
      home.day = null;
      home.unfolded = false;
    },
    title: () => longDate(new Date()),
  };
})();
