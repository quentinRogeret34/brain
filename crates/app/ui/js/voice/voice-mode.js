import { applyProposal, ignoreProposal, renderProposalCard, restoreRevision } from "../chat/proposals.js";
import { normalizeMessage } from "../chat/state.js";
import { refreshChatThreads } from "../chat/threads.js";
import { invoke, listen } from "../core/backend.js";
import { dailyTitle, dateKey } from "../core/dates.js";
import { $, el, icon } from "../core/dom.js";
import { closeFloating } from "../core/menu.js";
import { state } from "../core/state.js";
import { plainText } from "../core/text.js";
import { toast } from "../core/toast.js";
import { updateFeed } from "../feed/feed.js";
import { openNote } from "../note/note.js";
import { flushSave } from "../note/save.js";
import { refreshReminders } from "../reminders/reminders.js";
import { formatCanonicalTag, formatReminderLabel } from "../reminders/tags.js";
import { openSettings } from "../shell/settings.js";
import { refreshBoards } from "../shell/sidebar.js";
import { startDictation } from "./dictation.js";
import { createMeter } from "./meter.js";
import { splitTitle, tomorrowMorning } from "./spoken.js";

const PHASE_HINTS = {
  loading: "Préparation...",
  listening: "Je t'écoute",
  dictating: "Je prends ta note. Dis « terminé » à la fin.",
  confirming: "Dis « oui » pour valider, « non » pour ignorer.",
  thinking: "Je cherche dans tes notes...",
  speaking: "Espace pour m'interrompre",
  paused: "En pause. Espace pour reprendre.",
};

const TOUCH_HINTS = { speaking: "Touche le bouton pour m'interrompre", paused: "En pause. Touche le bouton pour reprendre." };

const EXAMPLES = [
  "« Note que Paul préfère le mardi »",
  "« Prends une note », puis dicte et dis « terminé »",
  "« Qu'est-ce que j'ai noté sur le budget ? »",
  "« Ajoute du lait à ma liste de courses »",
  "« Rappelle-moi demain à 9 h d'appeler Paul »",
  "« Annule » ou « stop »",
];

/** Lets the end of the answer fade out of the room before listening again. */
const ECHO_DELAY = 250;
const SENTENCE_END = /[.!?…]["»)]?\s+(?=\S)|\n+/g;

let phase = "closed";

/** Null unless a note is being dictated over several utterances. */
let draft = null;

/** The changes shown on screen that wait for a yes, each with what draws its card again. */
let proposed = [];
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

const isPhone = () => Boolean(state.platform?.mobile);

function setPhase(next) {
  phase = next;
  dialog().dataset.phase = next;
  const hint = $("#vm-hint");
  const waiting = next !== "listening" ? next : draft !== null ? "dictating" : proposed.length ? "confirming" : next;
  if (hint) hint.textContent = (isPhone() && TOUCH_HINTS[waiting]) || (PHASE_HINTS[waiting] ?? "");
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

export async function openVoiceMode() {
  if (isOpen()) return;
  closeFloating();
  setPhase("loading");
  dialog().showModal();
  const current = run;
  try {
    const { engine, has_key: hasKey, local } = await invoke("voice_engine_status");
    if (current !== run) return;
    // Who used the local model before Voxtral came, and has no key, has nothing to choose.
    const usesLocal = Boolean(local) && (engine === "local" || (!engine && !hasKey && local.ready));
    if (usesLocal ? local.ready : engine === "voxtral" && hasKey) await startSession();
    else if (usesLocal) renderInstall(local);
    else renderChoice(hasKey, local);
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
  proposed = [];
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

function head() {
  return el(
    "div",
    { class: "vm-head" },
    el("h2", { class: "dialog-title", text: "Mode vocal" }),
    el("button", { type: "button", class: "icon-btn", "aria-label": "Fermer", title: "Fermer (Échap)", onclick: close }, icon("x")),
  );
}

const megabytes = (bytes) => `${Math.round(bytes / 1e6)} Mo`;

function renderChoice(hasKey, local) {
  setPhase("choice");
  const pick = async (engine) => {
    await saveVoiceEngine(engine);
    retry();
  };
  const addKey = async () => {
    await close();
    openSettings("ai");
  };
  const option = (title, text, label, style, onclick) =>
    el(
      "li",
      { class: "vm-engine" },
      el("h3", { text: title }),
      el("p", { class: "voice-message", text }),
      el("button", { type: "button", class: `btn ${style}`, text: label, onclick }),
    );
  dialog().replaceChildren(
    head(),
    el(
      "ul",
      { class: "vm-engines" },
      option(
        "Voxtral, la voix de Mistral",
        "Comprend mieux et répond avec une voix naturelle. Tes phrases et les réponses passent par OpenRouter et Mistral, qui ne les conservent pas. Moins d'un centime par échange, en plus du modèle de chat.",
        hasKey ? "Utiliser Voxtral" : "Ajouter une clé OpenRouter",
        "btn-primary",
        hasKey ? () => pick("voxtral") : addKey,
      ),
      local &&
        option(
          "Sur cette machine",
          `Ta voix ne sort pas d'ici.${local.ready ? "" : ` Il faut télécharger une fois le modèle vocal (${megabytes(local.bytes)}).`} Les réponses sont lues par la voix du système.`,
          "Rester en local",
          "btn-secondary",
          () => pick("local"),
        ),
    ),
  );
}

function renderInstall(engine) {
  setPhase("install");
  const size = megabytes(engine.bytes);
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
      else toast("Mode vocal prêt", { action: "Ouvrir", onAction: openVoiceMode });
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
  openVoiceMode();
}

function renderConversation() {
  meter = createMeter();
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

function say(text) {
  const spoken = plainText(text.replace(/```[\s\S]*?(```|$)/g, " ").replace(/https?:\/\/\S+/g, "")).trim();
  if (!spoken) return speech;
  const mine = speechRun;
  invoke("voice_prepare", { text: spoken }).catch(() => {});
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
  const command = await invoke("route_dictation", { text, dictating: draft !== null, confirming: proposed.length > 0 });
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
  async accept() {
    for (const { proposal, onChange } of proposed) {
      if (!(await applyProposal(proposal, onChange))) return reply("Je n'ai pas réussi à appliquer ce changement.");
    }
    await reply("C'est fait.");
  },
  async refuse() {
    ignoreProposed();
    await reply("D'accord, je ne change rien.");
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
  const { title, body } = splitTitle(text.trim());
  const boardId = state.view === "board" ? state.boardId : null;
  const created = await invoke("create_note", { boardId });
  const item = await invoke("save_item", { id: created.id, title, body });
  await refreshBoards();
  if (state.view !== "note") updateFeed();
  invoke("index_item", { id: item.id }).catch(() => {});
  return item;
}

const undoCreation = (id) => ({
  message: "C'est annulé, la note est à la corbeille.",
  undo: async () => {
    await invoke("trash_item", { id });
    await refreshBoards();
    if (state.view !== "note") updateFeed();
  },
});

function undoOf(proposal, { itemId, revisionId }) {
  if (proposal.kind === "create_note") return undoCreation(itemId);
  if (!revisionId) return null;
  return { message: "C'est annulé, la note est revenue comme avant.", undo: () => restoreRevision(revisionId, itemId) };
}

async function confirmNote(text) {
  const item = await saveNote(text);
  lastSaved = undoCreation(item.id);
  addTurn("brain", "C'est noté.", item);
  await say(`C'est noté : ${item.title}`);
}

async function saveReminder(text) {
  const intent = await invoke("interpret_dictation", { text });
  const at = intent.remind_at ?? tomorrowMorning().getTime();
  const task = intent.text.replace(/\s+/g, " ");
  const line = `- [ ] ${task} ${formatCanonicalTag(at, intent.recurrence)}`;
  const today = new Date();
  await flushSave();
  const item = await invoke("capture_to_daily", { date: dateKey(today), title: dailyTitle(today), line });
  lastSaved = { message: "Rappel annulé.", undo: () => removeLine(item.id, line) };
  const when = formatReminderLabel(at, intent.recurrence).label.toLowerCase().replace(" · ", " à ");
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
  await refreshReminders();
  if (state.view !== "note") updateFeed();
}

function ignoreProposed() {
  for (const { proposal, onChange } of proposed) ignoreProposal(proposal, onChange);
}

/** Shows a change on screen. Its buttons do the same as answering aloud. */
function showProposal(proposal) {
  const slot = el("li", { class: "vm-proposal" });
  const onChange = (applied) => {
    if (applied) lastSaved = undoOf(proposal, applied);
    proposed = proposed.filter((entry) => entry.proposal !== proposal);
    slot.replaceChildren(renderProposalCard(proposal, onChange));
    if (phase === "listening") setPhase("listening");
  };
  slot.append(renderProposalCard(proposal, onChange));
  proposed.push({ proposal, onChange });
  const log = $("#vm-log");
  log?.append(slot);
  slot.scrollIntoView({ block: "nearest" });
}

async function ask(question, current) {
  ignoreProposed();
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
  const mine = { id: `voice-${Date.now()}`, text: "", said: 0, node: addTurn("brain", "") };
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
      runId: mine.id,
    });
    if (answer !== mine) return;
    const { content, proposals } = normalizeMessage(message);
    mine.text = content;
    showAnswer(mine);
    say(mine.text.slice(mine.said));
    proposals.forEach(showProposal);
    if (proposals.length) say(`${content.trim() ? "" : `${proposals.map(({ title }) => title).join(", ")}. `}Je valide ?`);
    await speech;
  } catch (error) {
    if (answer !== mine) return;
    mine.node?.closest("li").remove();
    throw error;
  } finally {
    if (answer === mine) answer = null;
    refreshChatThreads();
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

/** On a phone, the button dictates until the user turns the assistant on. */
const opensDictation = () => isPhone() && state.settings.voice_engine !== "voxtral";

function labelVoiceButton() {
  const button = $("#voice-fab");
  button.title = isPhone() ? "" : "Mode vocal (⌘⇧J)";
  button.setAttribute("aria-label", opensDictation() ? "Dicter une note ou un rappel" : "Mode vocal");
}

export async function saveVoiceEngine(engine) {
  await invoke("set_pref", { key: "voice_engine", value: engine });
  state.settings.voice_engine = engine;
  labelVoiceButton();
}

export function bindVoiceMode() {
  document.body.classList.add("has-voice");
  labelVoiceButton();
  $("#voice-fab").addEventListener("click", () => (opensDictation() ? startDictation() : openVoiceMode()));
  document.addEventListener("visibilitychange", () => {
    if (document.hidden && isPhone()) close();
  });
  $("#nav-voice").addEventListener("click", openVoiceMode);
  dialog().addEventListener("cancel", (event) => {
    event.preventDefault();
    close();
  });
  dialog().addEventListener("keydown", (event) => {
    if (event.code !== "Space" || event.target.closest("button:not(.voice-orb)")) return;
    event.preventDefault();
    if (!event.repeat) orbAction();
  });
  listen("voice-heard", ({ payload }) => onHeard(payload));
  listen("voice-unheard", ({ payload }) => {
    if (phase === "listening") $("#vm-hint").textContent = `Je n'ai pas pu t'écouter : ${payload}.`;
  });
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
    if (answer && payload.run_id === answer.id) onDelta(payload.text);
  });
}
