const HOST = "app.brain.notes";
const DEFAULT_BOARD = "Liens";

const $ = (id) => document.getElementById(id);

function setStatus(text, isError = false) {
  $("status").textContent = text;
  $("status").classList.toggle("is-error", isError);
}

async function ask(message) {
  let answer;
  try {
    answer = await chrome.runtime.sendNativeMessage(HOST, message);
  } catch (error) {
    console.error(error);
    throw new Error("Brain ne répond pas. Ouvre Brain, puis Réglages > Intégrations > Connecter Chrome.");
  }
  if (answer.error) throw new Error(`Enregistrement impossible : ${answer.error}`);
  return answer;
}

const PAGE_SCRIPTS = ["vendor/readability.js", "vendor/turndown.js", "vendor/turndown-plugin-gfm.js", "read-page.js"];
const UNREADABLE = { selection: "", title: "", text: "" };

/** Chrome refuses scripts in its own pages, its store and its PDF viewer. */
async function readTab(tab) {
  try {
    const [{ result }] = await chrome.scripting.executeScript({ target: { tabId: tab.id }, files: PAGE_SCRIPTS });
    return result ?? UNREADABLE;
  } catch {
    return UNREADABLE;
  }
}

const place = ({ title, board }) => (board ? `"${title}", dans ${board}` : `"${title}"`);

function fillBoards(boards) {
  const links = boards.find((board) => board.name === DEFAULT_BOARD);
  const others = boards.filter((board) => board !== links);
  $("board").replaceChildren(
    new Option(DEFAULT_BOARD, links?.id ?? ""),
    ...others.map((board) => new Option(board.name, board.id)),
  );
}

async function save(tab, page) {
  $("save").disabled = true;
  setStatus("");
  try {
    const { saved, created } = await ask({
      action: "save",
      url: tab.url,
      title: $("title").value,
      board_id: $("board").value || null,
      comment: $("comment").value,
      selection: page.selection,
      text: page.text,
      private: $("private").checked,
    });
    $("form").hidden = true;
    setStatus(`${created ? "Enregistré" : "Déjà dans Brain"} : ${place(saved)}`);
  } catch (error) {
    setStatus(error.message, true);
    $("save").disabled = false;
  }
}

async function open() {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  if (!tab?.url) throw new Error("Cette page ne peut pas être enregistrée.");
  const [page, { boards, saved }] = await Promise.all([readTab(tab), ask({ action: "look", url: tab.url })]);
  if (saved) {
    setStatus(`Déjà dans Brain : ${place(saved)}`);
    return;
  }
  $("title").value = page.title || tab.title || "";
  fillBoards(boards);
  $("selection").hidden = !page.selection.trim();
  $("no-text").hidden = Boolean(page.text.trim());
  $("form").hidden = false;
  setStatus("");
  $("comment").focus();
  $("form").addEventListener("submit", (event) => {
    event.preventDefault();
    save(tab, page);
  });
  $("comment").addEventListener("keydown", (event) => {
    if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) $("form").requestSubmit();
  });
}

open().catch((error) => setStatus(error.message, true));
