/* Home page: today's agenda, the notes worth rereading today, and a field to write or to ask. */
(() => {
  const MAX_LATE = 3;
  const MAX_TASKS = 5;
  const MAX_USEFUL = 3;
  const MAX_RECENT = 4;
  const MAX_PINNED = 2;
  const MAX_PASSAGES = 3;
  const MAX_CONTEXT_NOTES = 5;
  const PHONE_ROWS = 2;
  const PASSAGE_CHARS = 220;
  const REASON_ICONS = { link: "link", near: "sparkles", review: "restore" };

  const home = {
    day: null,
    renderedOn: null,
    unfolded: false,
    memoryRun: 0,
    mode: "note",
    reminder: null,
    refused: false,
    saving: false,
    askRun: 0,
    ask: null,
  };

  const field = $("#home-input");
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
      el("span", { class: "day-time", text: time ?? "", title }),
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
    const undated = tasks.slice(0, MAX_TASKS).map(({ item, task }) =>
      dayRow({
        mark: doneBox(task.text, () => toggleTaskLine(item, task.index)),
        text: task.text,
        source: sourceName(item),
        onOpen: () => openNote(item.id, { lineIndex: task.index }),
      }),
    );

    let next = [...nodes(after), ...undated];
    const folded = isPhone() && !home.unfolded && next.length > PHONE_ROWS + 1 ? next.length - PHONE_ROWS : 0;
    if (folded) next = next.slice(0, PHONE_ROWS);
    const firstUndated = next.findIndex((node) => undated.includes(node));
    if (firstUndated >= 0) next.splice(firstUndated, 0, el("li", { class: "home-label day-label", text: "Sans heure" }));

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
      !due.length &&
        !tasks.length &&
        el("p", {
          class: "home-hint",
          text: state.platform?.mobile
            ? "Rien de prévu. Touche le micro pour dicter un rappel."
            : "Rien de prévu. Écris « Rappelle-moi d'appeler Paul demain à 9h » dans le champ pour créer un rappel.",
        }),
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
      {},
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

  /* Field */

  function renderField() {
    const asking = home.mode === "ask";
    const text = field.value.trim();
    const pending = text && text !== home.ask?.question;
    document.querySelectorAll("#home-modes button").forEach((button) => {
      const active = button.dataset.mode === home.mode;
      button.classList.toggle("is-active", active);
      button.setAttribute("aria-pressed", String(active));
    });
    field.placeholder = asking ? "à ta mémoire" : "dans la note du jour";
    field.enterKeyHint = asking ? "search" : "done";
    field.setAttribute("aria-label", asking ? "Demander à ta mémoire" : "Noter dans la note du jour");
    const send = asking ? "Demander" : "Ajouter à la note du jour";
    $("#home-send").hidden = !pending;
    $("#home-send").title = send;
    $("#home-send").setAttribute("aria-label", send);
    $("#home-clear").hidden = !home.ask;
    $("#home-voice").hidden = Boolean(pending || home.ask);
    const chip = $("#home-reminder");
    chip.hidden = !home.reminder;
    if (!home.reminder) return;
    chip.classList.toggle("is-today", !home.refused);
    chip.setAttribute("aria-pressed", String(!home.refused));
    chip.title = home.refused ? "Cliquer pour créer un rappel" : "Cliquer pour garder une simple note";
    chip.replaceChildren(icon("bell"), el("span", { text: window.BrainReminders.formatLabel(home.reminder.at, home.reminder.recurrence).label }));
  }

  async function detectReminder() {
    const text = field.value.trim();
    const plain = home.mode === "note" && text && !window.BrainReminders.extractFirstTag(text);
    const intent = plain ? await invoke("interpret_dictation", { text }).catch(() => null) : null;
    if (text !== field.value.trim()) return;
    const morning = addDays(new Date(), 1).setHours(9, 0, 0, 0);
    home.reminder = intent?.is_reminder ? { text: intent.text, at: intent.remind_at ?? morning, recurrence: intent.recurrence } : null;
    if (!home.reminder) home.refused = false;
    renderField();
  }

  async function writeInDaily() {
    await detectReminder();
    const text = field.value.trim();
    const { formatCanonicalTag, extractFirstTag } = window.BrainReminders;
    const now = new Date();
    let line = `- ${timeOf(now)} ${text}`;
    if (TASK_LINE.test(text)) line = text;
    else if (home.reminder && !home.refused) line = `- [ ] ${home.reminder.text} ${formatCanonicalTag(home.reminder.at, home.reminder.recurrence)}`;
    else if (extractFirstTag(text)) line = `- [ ] ${text}`;
    await call("capture_to_daily", { date: dateKey(now), title: dailyTitle(now), line });
    field.value = "";
    await detectReminder();
  }

  function setMode(mode) {
    home.mode = mode;
    if (mode === "note") clearAsk();
    detectReminder();
    field.focus();
  }

  /* Ask */

  const fold = (text) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

  /** Same word or its plural: "four" must not mark "fournil". */
  function matches(word, terms) {
    const wanted = fold(word);
    return terms.some((term) => wanted.startsWith(term) && wanted.length <= term.length + 2);
  }

  /** The line of the note that answers best, with the searched words marked. */
  function bestPassage(item, terms) {
    const lines = plainText(item.body)
      .split("\n")
      .map((line) => line.trim())
      .filter(Boolean);
    const score = (line) => new Set((line.match(/[\p{L}\p{N}]+/gu) ?? []).filter((word) => matches(word, terms)).map(fold)).size;
    const best = lines.reduce((found, line) => (score(line) > score(found) ? line : found), "") || entryPreview(item);
    const words = best.split(/([\p{L}\p{N}]+)/u);
    let start = 0;
    const first = words.findIndex((word) => matches(word, terms));
    if (first > 0 && best.length > PASSAGE_CHARS) {
      start = first;
      for (let length = 0; start > 0 && length < PASSAGE_CHARS / 3; start -= 1) length += words[start - 1].length;
    }
    let length = 0;
    const kept = words.slice(start).filter((word) => (length += word.length) <= PASSAGE_CHARS);
    return el(
      "span",
      { class: "passage-text" },
      ...[start > 0 && "... ", ...kept.map((word) => (matches(word, terms) ? el("mark", { text: word }) : word)), length > PASSAGE_CHARS && "..."].filter(Boolean),
    );
  }

  function passageRow(item, terms) {
    const board = boardName(item.board_id);
    return el(
      "li",
      {},
      el(
        "button",
        { type: "button", class: "passage", onclick: (event) => openNote(item.id, { newTab: event.metaKey || event.ctrlKey }) },
        el("span", { class: "passage-title", text: item.title || UNTITLED }),
        el("span", { class: "passage-reason", text: [shortDate(item.updated_at), board].filter(Boolean).join(", ") }),
        bestPassage(item, terms),
      ),
    );
  }

  function answerLabel({ pending, error, citations }) {
    if (pending) return "Réflexion en cours...";
    if (error) return "Pas de réponse";
    return citations.length ? `À partir de ${plural(citations.length, "note")}` : "Réponse de l'IA";
  }

  /** The sources are listed under the answer, so "([[Titre]])" would say them twice. */
  const withoutSources = (text) => text.replace(/\s*\(\[\[[^()]*(?:\)|$)/g, "");

  function answerNodes(ask) {
    return [
      el("p", { class: ask.error ? "ask-label is-error" : "ask-label", role: "status" }, icon(ask.error ? "alert" : "sparkles"), el("span", { text: answerLabel(ask) })),
      ask.error ? el("p", { class: "ask-text", text: ask.error }) : el("div", { class: "ask-text" }, window.BrainChat.renderMarkdown(withoutSources(ask.text))),
      !ask.pending && window.BrainChat.renderCitations(ask.citations),
      ask.error && /Réglages/.test(ask.error) && el("div", { class: "ask-actions" }, el("button", { type: "button", class: "btn btn-secondary", text: "Ouvrir les réglages", onclick: () => openSettings("ai") })),
      !ask.pending &&
        !ask.error &&
        el(
          "div",
          { class: "ask-actions" },
          el("button", { type: "button", class: "btn btn-secondary", text: "Garder dans une note", onclick: () => keepAnswer(ask) }),
          el("button", { type: "button", class: "btn btn-secondary", text: "Continuer dans le chat", onclick: () => window.BrainChat.open({ threadId: ask.threadId }) }),
        ),
    ].filter(Boolean);
  }

  const renderAnswer = () => $("#ask-answer")?.replaceChildren(...answerNodes(home.ask));

  function renderAsk() {
    const { ask } = home;
    const host = $("#home-ask");
    host.hidden = !ask;
    $("#home-columns").hidden = Boolean(ask) || !state.allItems.length;
    if (!ask) return host.replaceChildren();
    const passages = ask.items?.slice(0, MAX_PASSAGES) ?? [];
    const others = ask.items?.slice(MAX_PASSAGES) ?? [];
    const shown = ask.showAll ? others : others.slice(0, MAX_RECENT);
    host.replaceChildren(
      ...[
        el("section", { id: "ask-answer", class: "ask-answer", "aria-label": "Réponse" }),
        ask.items &&
          el(
            "section",
            { class: "ask-passages" },
            el("h2", { class: "home-title", text: "Passages retrouvés" }),
            passages.length ? el("ul", { class: "passages" }, ...passages.map((item) => passageRow(item, ask.terms))) : el("p", { class: "home-hint", text: "Aucune note ne parle de ça." }),
          ),
        others.length > 0 &&
          el(
            "section",
            { class: "ask-others" },
            el(
              "div",
              { class: "home-label-row" },
              el("h2", { class: "home-label", text: "Aussi dans ta mémoire" }),
              shown.length < others.length &&
                link("Tous les résultats", () => {
                  ask.showAll = true;
                  renderAsk();
                }),
            ),
            el("ul", { class: "memory-list" }, ...shown.map(memoryRow)),
          ),
      ].filter(Boolean),
    );
    renderAnswer();
  }

  async function askMemory(question) {
    clearAsk();
    const run = ++home.askRun;
    const ask = { question, pending: true, text: "", citations: [], error: null, items: null, terms: [], threadId: null };
    home.ask = ask;
    renderField();
    renderAsk();
    try {
      const found = await call("search_question", { question });
      if (run !== home.askRun) return;
      ask.items = found.items;
      ask.terms = found.terms.map(fold);
      renderAsk();
      const title = question.length > 48 ? `${question.slice(0, 48).trim()}...` : question;
      const thread = await invoke("create_chat_thread", { title, agent: "chat", scopeKind: "all", scopeId: null });
      ask.threadId = thread.id;
      if (run !== home.askRun) return dropThread(thread.id);
      const attachedIds = found.items.filter((item) => !item.private).slice(0, MAX_CONTEXT_NOTES).map((item) => item.id);
      const message = await invoke("send_chat_message", { threadId: thread.id, agent: "chat", prompt: question, scopeKind: "all", scopeId: null, attachedIds });
      ask.text = message.content;
      ask.citations = JSON.parse(message.citations_json || "[]");
      const cited = ask.citations.map(({ id }) => state.allItems.find((item) => item.id === id)).filter(Boolean);
      ask.items = [...new Map([...cited, ...ask.items].map((item) => [item.id, item])).values()];
    } catch (error) {
      ask.error = String(error);
      if (ask.threadId) dropThread(ask.threadId);
    }
    ask.pending = false;
    window.BrainChat.refreshThreads();
    if (run === home.askRun) renderAsk();
  }

  const dropThread = (id) => invoke("delete_chat_thread", { id }).then(() => window.BrainChat.refreshThreads(), () => {});

  function clearAsk() {
    const { ask } = home;
    if (!ask) return;
    home.askRun += 1;
    home.ask = null;
    if (ask.pending && ask.threadId) invoke("stop_chat_stream", { threadId: ask.threadId }).catch(() => {});
    renderAsk();
  }

  async function keepAnswer({ question, text }) {
    const item = await call("create_note", { boardId: null });
    await call("save_item", { id: item.id, title: question, body: text });
    await refreshBoards();
    await openNote(item.id);
    toast("Réponse gardée dans une note");
  }

  /* Wiring */

  $("#home-form").addEventListener("submit", async (event) => {
    event.preventDefault();
    const text = field.value.trim();
    if (!text || home.saving) return;
    if (home.mode === "ask") {
      if (state.platform?.mobile) field.blur();
      return askMemory(text);
    }
    home.saving = true;
    try {
      await writeInDaily();
    } finally {
      home.saving = false;
    }
  });
  field.addEventListener("input", () => {
    renderField();
    detectReminder();
  });
  field.addEventListener("keydown", (event) => {
    if (event.key !== "Escape" || (!field.value && !home.ask)) return;
    event.stopPropagation();
    clearField();
  });
  function clearField() {
    field.value = "";
    clearAsk();
    detectReminder();
  }
  document.querySelectorAll("#home-modes button").forEach((button) => button.addEventListener("click", () => setMode(button.dataset.mode)));
  $("#home-clear").addEventListener("click", () => {
    clearField();
    field.focus();
  });
  $("#home-voice").addEventListener("click", () => window.BrainVoiceMode?.open());
  $("#home-reminder").addEventListener("click", () => {
    home.refused = !home.refused;
    renderField();
    field.focus();
  });

  window.__TAURI__.event?.listen("chat-delta", ({ payload }) => {
    const { ask } = home;
    if (!ask?.pending || payload?.thread_id !== ask.threadId) return;
    ask.text += payload.text;
    renderAnswer();
  });

  setInterval(() => {
    if (state.view !== "home" || document.hidden) return;
    if (home.renderedOn !== todayKey()) renderFeed();
    else if (!$("#home-day").contains(document.activeElement)) renderDay();
  }, 30000);

  window.BrainHome = {
    render() {
      renderField();
      renderAsk();
      renderDay();
      if (state.allItems.length) renderMemory();
      window.BrainReminders.refresh();
    },
    renderDay,
    reset() {
      home.day = null;
      home.unfolded = false;
      clearField();
    },
    title: () => longDate(new Date()),
  };
})();
