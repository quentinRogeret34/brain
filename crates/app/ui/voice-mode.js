/* Hands-free mode on Mac and Linux: talk to take notes and to question them, Brain answers aloud. */
(() => {
  const PHASE_HINTS = {
    loading: "Préparation...",
    listening: "Je t'écoute",
    dictating: "Je prends ta note. Dis « terminé » à la fin.",
    thinking: "Je cherche dans tes notes...",
    speaking: "Espace pour m'interrompre",
    paused: "En pause. Espace pour reprendre.",
  };
  const EXAMPLES = [
    "« Note que Paul préfère le mardi »",
    "« Prends une note », puis dicte et dis « terminé »",
    "« Qu'est-ce que j'ai noté sur le budget ? »",
    "« Rappelle-moi demain à 9 h d'appeler Paul »",
    "« Annule » ou « stop »",
  ];
  /** Lets the end of the answer fade out of the room before listening again. */
  const ECHO_DELAY = 250;
  const SENTENCE_END = /[.!?…]["»)]?\s+(?=\S)|\n+/g;

  let phase = "closed";
  /** Null unless a note is being dictated over several utterances. */
  let draft = null;
  let meter = null;
  let lastSaved = null;
  let threadId = null;
  let answer = null;
  let heard = [];
  let busy = false;
  /** Changes when a session closes, so that what was in flight is ignored. */
  let run = 0;
  let speech = Promise.resolve();
  let speechRun = 0;

  const dialog = () => $("#voice-mode");
  const isOpen = () => phase !== "closed";

  function setPhase(next) {
    phase = next;
    dialog().dataset.phase = next;
    const hint = $("#vm-hint");
    if (hint) hint.textContent = PHASE_HINTS[next === "listening" && draft !== null ? "dictating" : next] ?? "";
    $("#vm-orb")?.setAttribute("aria-label", next === "listening" ? "Mettre en pause" : next === "paused" ? "Reprendre" : "Interrompre");
    if (next !== "listening") {
      $("#vm-orb")?.style.setProperty("--level", "0");
      meter?.flatten();
    }
    if (draft === null && meter) {
      meter.stopClock();
      meter.clock.hidden = true;
    }
  }

  const mute = (muted) => invoke("voice_session_mute", { muted }).catch(() => {});

  /* Opening and closing */

  async function open() {
    if (state.platform?.mobile || isOpen()) return;
    closeFloating();
    setPhase("loading");
    dialog().showModal();
    const current = run;
    try {
      const engine = await invoke("voice_engine_status");
      if (current !== run) return;
      if (engine.ready) await startSession();
      else renderInstall(engine);
    } catch (error) {
      if (current === run) renderError(String(error));
    }
  }

  async function startSession() {
    const current = run;
    renderConversation();
    setPhase("loading");
    try {
      await invoke("voice_session_start");
      if (current !== run) return invoke("voice_session_stop");
      setPhase("listening");
    } catch (error) {
      if (current === run) renderError(String(error));
    }
  }

  async function close() {
    if (!isOpen()) return;
    const unfinished = draft;
    run += 1;
    heard = [];
    draft = null;
    lastSaved = null;
    stopAnswer();
    threadId = null;
    phase = "closed";
    if (dialog().open) dialog().close();
    invoke("voice_session_stop").catch(() => {});
    if (unfinished?.trim()) {
      const item = await saveNote(unfinished);
      toast("Note dictée enregistrée", { action: "Ouvrir", onAction: () => openNote(item.id) });
    }
  }

  /* Rendering */

  function head() {
    return el(
      "div",
      { class: "vm-head" },
      el("h2", { class: "dialog-title", text: "Mode vocal" }),
      el("button", { type: "button", class: "icon-btn", "aria-label": "Fermer", title: "Fermer (Échap)", onclick: close }, icon("x")),
    );
  }

  function renderInstall(engine) {
    setPhase("install");
    const size = `${Math.round(engine.bytes / 1e6)} Mo`;
    const progress = el("progress", { class: "vm-progress", max: "100", value: "0", hidden: true, "aria-label": "Téléchargement" });
    const label = el("p", {
      class: "voice-message",
      role: "status",
      text: `Brain transcrit ta voix sur ta machine, sans envoyer le son. Il faut télécharger une fois le modèle vocal (${size}).`,
    });
    const button = el("button", { type: "button", class: "btn btn-primary", text: "Télécharger", onclick: install });
    progress.id = "vm-progress";
    dialog().replaceChildren(head(), label, progress, el("div", { class: "vm-foot" }, button));
    if (engine.installing) waitForInstall();

    function waitForInstall() {
      button.disabled = true;
      progress.hidden = false;
      label.textContent = `Téléchargement du modèle vocal (${size}). Tu peux fermer cette fenêtre, il continue.`;
    }

    async function install() {
      const current = run;
      waitForInstall();
      try {
        await invoke("voice_engine_install");
        if (current === run) await startSession();
        else toast("Mode vocal prêt", { action: "Ouvrir", onAction: open });
      } catch (error) {
        if (current === run) renderError(String(error));
        else toast(String(error), { error: true });
      }
    }
  }

  function renderError(message) {
    invoke("voice_session_stop").catch(() => {});
    setPhase("error");
    dialog().replaceChildren(
      head(),
      el("p", { class: "voice-message", role: "alert", text: message }),
      el("div", { class: "vm-foot" }, el("button", { type: "button", class: "btn btn-primary", text: "Réessayer", onclick: retry })),
    );
  }

  function retry() {
    phase = "closed";
    dialog().close();
    open();
  }

  function renderConversation() {
    meter = window.BrainVoice.createMeter();
    dialog().replaceChildren(
      head(),
      el("ul", { class: "vm-log", id: "vm-log", "aria-live": "polite" }, ...EXAMPLES.map((text) => el("li", { class: "vm-example", text }))),
      meter.node,
      el("button", { type: "button", class: "voice-orb", id: "vm-orb", onclick: orbAction }, icon("mic")),
      el("p", { class: "voice-hint", id: "vm-hint", role: "status" }),
    );
  }

  function addTurn(author, text, item) {
    const log = $("#vm-log");
    if (!log) return null;
    log.querySelectorAll(".vm-example").forEach((node) => node.remove());
    const content = el("p", { text });
    const node = el("li", { class: `vm-turn is-${author}` }, content, item && openButton(item));
    log.append(node);
    log.scrollTop = log.scrollHeight;
    return content;
  }

  function openButton(item) {
    const show = async () => {
      await close();
      openNote(item.id);
    };
    return el("button", { type: "button", class: "btn btn-secondary btn-sm", text: item.title || "Ouvrir la note", onclick: show });
  }

  /* Brain's voice */

  function say(text) {
    const spoken = plainText(text.replace(/```[\s\S]*?(```|$)/g, " ").replace(/https?:\/\/\S+/g, "")).trim();
    if (!spoken) return speech;
    const mine = speechRun;
    speech = speech.then(async () => {
      if (mine !== speechRun) return;
      setPhase("speaking");
      try {
        await invoke("voice_speak", { text: spoken });
      } catch (error) {
        if (mine !== speechRun) return;
        speechRun += 1;
        toast(String(error), { error: true });
      }
    });
    return speech;
  }

  async function reply(text, item) {
    addTurn("brain", text, item);
    await say(text);
  }

  function stopAnswer() {
    speechRun += 1;
    invoke("voice_hush").catch(() => {});
    if (answer) {
      invoke("stop_chat_stream", { threadId }).catch(() => {});
      answer = null;
    }
  }

  function orbAction() {
    if (phase === "listening") {
      mute(true);
      setPhase("paused");
    } else if (phase === "paused") {
      mute(false);
      setPhase("listening");
    } else if (phase === "speaking" || phase === "thinking") {
      stopAnswer();
    }
  }

  /* What was said */

  async function onHeard(text) {
    if (!isOpen() || !text) return;
    heard.push(text);
    if (busy) return;
    busy = true;
    const current = run;
    try {
      while (heard.length && current === run) await handle(heard.shift(), current);
    } finally {
      busy = false;
    }
    if (heard.length) onHeard(heard.shift());
  }

  async function handle(text, current) {
    const command = await invoke("route_dictation", { text, dictating: draft !== null });
    if (current !== run) return;
    if (command.kind === "note" && draft !== null) return appendToDraft(command.text);
    if (command.kind === "stop") return close();

    const wasPaused = phase === "paused";
    mute(true);
    speechRun += 1;
    speech = Promise.resolve();
    addTurn("user", text);
    try {
      await ACTIONS[command.kind](command.text, current);
    } catch (error) {
      if (current === run) await reply(`Je n'ai pas réussi. ${error}`);
    }
    if (current !== run) return;
    await new Promise((done) => setTimeout(done, ECHO_DELAY));
    if (current !== run) return;
    setPhase(wasPaused ? "paused" : "listening");
    if (!wasPaused) mute(false);
  }

  const ACTIONS = {
    async start_note() {
      draft = "";
      await say("Je t'écoute.");
      meter.startClock();
    },
    async note(text) {
      await confirmNote(text);
    },
    async end_note(text) {
      const body = `${draft} ${text}`;
      if (!body.trim()) {
        draft = null;
        return reply("La note est vide, je ne garde rien.");
      }
      await confirmNote(body);
      draft = null;
    },
    async cancel() {
      if (draft !== null) {
        draft = null;
        return reply("Note abandonnée.");
      }
      if (!lastSaved) return reply("Il n'y a rien à annuler.");
      const { undo, message } = lastSaved;
      await undo();
      lastSaved = null;
      await reply(message);
    },
    reminder: saveReminder,
    question: ask,
  };

  function appendToDraft(text) {
    if (!text) return;
    draft = draft ? `${draft} ${text}` : text;
    addTurn("user", text);
  }

  async function saveNote(text) {
    const { title, body } = window.BrainVoice.splitTitle(text.trim());
    const boardId = state.view === "board" ? state.boardId : null;
    const created = await invoke("create_note", { boardId });
    const item = await invoke("save_item", { id: created.id, title, body });
    await refreshBoards();
    if (state.view !== "note") await loadFeed();
    invoke("index_item", { id: item.id }).catch(() => {});
    return item;
  }

  async function confirmNote(text) {
    const item = await saveNote(text);
    lastSaved = {
      message: "C'est annulé, la note est à la corbeille.",
      undo: async () => {
        await invoke("trash_item", { id: item.id });
        await refreshBoards();
        if (state.view !== "note") await loadFeed();
      },
    };
    addTurn("brain", "C'est noté.", item);
    await say(`C'est noté : ${item.title}`);
  }

  async function saveReminder(text) {
    const intent = await invoke("interpret_dictation", { text });
    const at = intent.remind_at ?? window.BrainVoice.tomorrowMorning().getTime();
    const task = intent.text.replace(/\s+/g, " ");
    const line = `- [ ] ${task} ${window.BrainReminders.formatCanonicalTag(at, intent.recurrence)}`;
    const today = new Date();
    await flushSave();
    const item = await invoke("capture_to_daily", { date: dateKey(today), title: dailyTitle(today), line });
    lastSaved = { message: "Rappel annulé.", undo: () => removeLine(item.id, line) };
    const when = window.BrainReminders.formatLabel(at, intent.recurrence).label.toLowerCase().replace(" · ", " à ");
    await reply(`Rappel programmé, ${when} : ${task}.`, item);
  }

  async function removeLine(id, line) {
    await flushSave();
    const item = await invoke("get_item", { id });
    if (!item) return;
    const lines = item.body.split("\n");
    const at = lines.lastIndexOf(line);
    if (at < 0) return;
    lines.splice(at, 1);
    await invoke("save_item", { id, title: item.title, body: lines.join("\n") });
    if (state.note?.id === id) await openNote(id);
    await refreshBoards();
    await window.BrainReminders.refresh();
    if (state.view !== "note") await loadFeed();
  }

  /* Questions */

  async function ask(question, current) {
    setPhase("thinking");
    await flushSave();
    const [scopeKind, scopeId] =
      state.view === "note" && state.note ? ["note", state.note.id] : state.view === "board" ? ["board", state.boardId] : ["all", null];
    if (!threadId) {
      const title = question.length > 48 ? `${question.slice(0, 48).trim()}...` : question;
      const thread = await invoke("create_chat_thread", { title, agent: "chat", scopeKind, scopeId });
      if (current !== run) return;
      threadId = thread.id;
    }
    const mine = { text: "", said: 0, node: addTurn("brain", "") };
    answer = mine;
    try {
      const message = await invoke("send_chat_message", {
        threadId,
        agent: "chat",
        prompt: question,
        scopeKind,
        scopeId,
        attachedIds: [],
        spoken: true,
      });
      if (answer !== mine) return;
      mine.text = message.content;
      showAnswer(mine);
      say(mine.text.slice(mine.said));
      await speech;
    } catch (error) {
      if (answer !== mine) return;
      mine.node?.closest("li").remove();
      throw error;
    } finally {
      if (answer === mine) answer = null;
      window.BrainChat?.refreshThreads();
    }
  }

  function showAnswer({ node, text }) {
    if (!node) return;
    node.textContent = plainText(text);
    const log = $("#vm-log");
    if (log) log.scrollTop = log.scrollHeight;
  }

  /** Says each sentence as soon as it is complete, without waiting for the whole answer. */
  function onDelta(chunk) {
    answer.text += chunk;
    showAnswer(answer);
    const insideCode = (answer.text.match(/```/g)?.length ?? 0) % 2 === 1;
    if (insideCode) return;
    const rest = answer.text.slice(answer.said);
    const last = [...rest.matchAll(SENTENCE_END)].at(-1);
    if (!last) return;
    const end = last.index + last[0].length;
    answer.said += end;
    say(rest.slice(0, end));
  }

  function bind() {
    if (state.platform?.mobile) return;
    document.body.classList.add("has-voice");
    const button = $("#voice-fab");
    button.title = "Mode vocal (⌘⇧J)";
    button.setAttribute("aria-label", "Mode vocal");
    button.addEventListener("click", open);
    $("#nav-voice").addEventListener("click", open);
    dialog().addEventListener("cancel", (event) => {
      event.preventDefault();
      close();
    });
    dialog().addEventListener("keydown", (event) => {
      if (event.code !== "Space" || event.target.closest("button:not(.voice-orb)")) return;
      event.preventDefault();
      if (!event.repeat) orbAction();
    });
    const listen = window.__TAURI__.event.listen;
    listen("voice-heard", ({ payload }) => onHeard(payload));
    listen("voice-level", ({ payload }) => {
      if (phase !== "listening") return;
      $("#vm-orb")?.style.setProperty("--level", payload.toFixed(2));
      meter.push(payload);
    });
    listen("voice-speaking", ({ payload }) => {
      if (phase === "listening") $("#vm-hint").textContent = payload ? "..." : "Un instant...";
    });
    listen("voice-silent", () => {
      if (!["listening", "paused"].includes(phase)) return;
      $("#vm-hint").textContent =
        state.platform?.os === "macos"
          ? "Aucun son reçu. Autorise Brain dans Réglages Système > Confidentialité et sécurité > Microphone."
          : "Aucun son reçu. Vérifie que ton micro n'est pas coupé.";
    });
    listen("voice-failed", ({ payload }) => {
      if (isOpen()) renderError(payload);
    });
    listen("voice-install", ({ payload }) => {
      const bar = $("#vm-progress");
      if (bar) bar.value = (payload.done / payload.total) * 100;
    });
    listen("voice-dismiss", close);
    listen("chat-delta", ({ payload }) => {
      if (answer && payload.thread_id === threadId) onDelta(payload.text);
    });
  }

  window.BrainVoiceMode = { bind, open };
})();
