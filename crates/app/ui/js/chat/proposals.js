import { boardPathName } from "../boards/tree.js";
import { call } from "../core/backend.js";
import { el, icon } from "../core/dom.js";
import { UNTITLED, boardName, state } from "../core/state.js";
import { toast } from "../core/toast.js";
import { updateFeed } from "../feed/feed.js";
import { openNote } from "../note/note.js";
import { flushSave } from "../note/save.js";
import { go } from "../shell/navigation.js";
import { refreshBoards } from "../shell/sidebar.js";
import { computeLineDiff } from "./diff.js";
import { noteChip } from "./inline.js";
import { codeLines } from "./markdown.js";
import { renderMessages } from "./messages.js";
import { chat, findItemById } from "./state.js";

async function applyProposal(proposal, cardNode) {
  const propId = proposal.id ?? `${proposal.kind}-${Date.now()}`;
  const btn = cardNode.querySelector(".chat-proposal-apply");
  if (btn) btn.disabled = true;

  try {
    await flushSave();
    const result = await call("apply_agent_proposal", { proposal });
    chat.proposalStates.set(propId, "applied");
    renderMessages();

    const itemId = result?.item_id ?? proposal.payload?.item_id ?? null;
    const revisionId = result?.revision_id ?? null;

    await refreshBoards();

    if (proposal.kind === "create_note") {
      toast(result?.message || `Note « ${proposal.payload?.title || UNTITLED} » créée`, {
        action: itemId ? "Ouvrir" : undefined,
        onAction: itemId ? () => openNote(itemId) : undefined,
      });
      if (state.view !== "note") updateFeed();
    } else if (proposal.kind === "create_board") {
      toast(result?.message || "Board créé", {
        action: itemId ? "Ouvrir" : undefined,
        onAction: itemId ? () => go("board", itemId) : undefined,
      });
    } else if (proposal.kind === "edit_note" || proposal.kind === "insert_snippet") {
      if (itemId && state.view === "note" && state.note?.id === itemId) {
        await openNote(itemId);
      } else if (state.view !== "note") {
        updateFeed();
      }
      toast(proposal.kind === "insert_snippet" ? "Extrait inséré dans la note" : "Modifications appliquées", {
        action: revisionId ? "Annuler" : undefined,
        onAction: revisionId
          ? async () => {
              await call("restore_revision", { revisionId });
              await refreshBoards();
              if (itemId && state.view === "note" && state.note?.id === itemId) await openNote(itemId);
              else if (state.view !== "note") updateFeed();
              toast("Version précédente restaurée");
            }
          : undefined,
      });
    } else if (proposal.kind === "classify_note") {
      if (itemId && state.view === "note" && state.note?.id === itemId) {
        await openNote(itemId);
      } else if (state.view !== "note") {
        updateFeed();
      }
      toast("Classement appliqué");
    } else {
      toast("Proposition appliquée");
    }
  } catch {
    if (btn) btn.disabled = false;
  }
}

function boardPathChip(path) {
  const name = path.map((part) => String(part).trim()).join(" / ");
  const known = state.boards.some((board) => boardPathName(board.id).toLowerCase() === name.toLowerCase());
  return el(
    "div",
    { class: "chat-classify-chips" },
    el("span", { class: "chip chat-classify-chip" }, icon("folder"), el("span", { text: known ? name : `${name} (nouveau)` })),
  );
}

export function renderProposalCard(proposal) {
  const propId = proposal.id ?? `${proposal.kind}-${proposal.title}`;
  const status = chat.proposalStates.get(propId) ?? proposal.status ?? "pending";
  const payload = proposal.payload ?? {};

  const kindLabels = {
    edit_note: "Modification proposée",
    insert_snippet: "Insertion proposée",
    create_note: "Nouvelle note proposée",
    create_board: "Nouveau board proposé",
    classify_note: "Classement proposé",
  };

  const card = el("div", {
    class: `chat-proposal${status === "applied" ? " is-applied" : status === "ignored" ? " is-ignored" : ""}`,
  });

  const head = el(
    "div",
    { class: "chat-proposal-head" },
    el("span", { class: "chat-proposal-badge" }, icon("sparkles"), el("span", { text: kindLabels[proposal.kind] ?? "Proposition IA" })),
    status === "applied"
      ? el("span", { class: "chat-proposal-state is-done" }, icon("check"), el("span", { text: "Appliqué" }))
      : status === "ignored"
        ? el("span", { class: "chat-proposal-state", text: "Ignoré" })
        : null,
  );
  card.append(head);

  if (proposal.title) {
    card.append(el("div", { class: "chat-proposal-title", text: proposal.title }));
  }
  if (proposal.summary && status === "pending") {
    card.append(el("p", { class: "chat-proposal-summary", text: proposal.summary }));
  }

  if (status === "pending") {
    if (Array.isArray(payload.board_path) && payload.board_path.length) card.append(boardPathChip(payload.board_path));
    if (proposal.kind === "edit_note") {
      const target = findItemById(payload.item_id) ?? state.note;
      const oldTitle = target?.title ?? "";
      const newTitle = payload.new_title ?? oldTitle;
      if (newTitle && newTitle !== oldTitle) {
        card.append(
          el(
            "div",
            { class: "chat-diff-title" },
            el("span", { class: "chat-diff-del", text: oldTitle || UNTITLED }),
            icon("arrow-right"),
            el("span", { class: "chat-diff-add", text: newTitle }),
          ),
        );
      }
      const diffLines = computeLineDiff(target?.body ?? "", payload.new_body ?? "");
      const maxShow = 36;
      const shown = diffLines.slice(0, maxShow);
      if (shown.length) {
        const diffBox = el("div", { class: "chat-diff" });
        for (const row of shown) {
          const prefix = row.kind === "add" ? "+ " : row.kind === "del" ? "- " : row.kind === "sep" ? "" : "  ";
          diffBox.append(
            el("div", {
              class: `chat-diff-line is-${row.kind}`,
              text: `${prefix}${row.text}`,
            }),
          );
        }
        if (diffLines.length > maxShow) {
          diffBox.append(el("div", { class: "chat-diff-line is-sep", text: `+ ${diffLines.length - maxShow} lignes supplémentaires` }));
        }
        card.append(diffBox);
      }
    } else if (proposal.kind === "insert_snippet") {
      const snippet = payload.snippet ?? "";
      if (snippet) {
        card.append(el("pre", { class: "chat-proposal-snippet" }, codeLines(snippet)));
      }
    } else if (proposal.kind === "create_note") {
      const excerpt = (payload.body ?? "").trim().slice(0, 320);
      if (payload.title) {
        card.append(el("div", { class: "chat-proposal-note-title" }, icon("lines"), el("span", { text: payload.title })));
      }
      if (excerpt) {
        card.append(el("p", { class: "chat-proposal-excerpt", text: excerpt + ((payload.body ?? "").length > 320 ? "…" : "") }));
      }
    } else if (proposal.kind === "classify_note") {
      const meta = el("div", { class: "chat-classify-chips" });
      const bName = payload.board_name ?? (payload.board_id ? boardName(payload.board_id) : null);
      if (bName) {
        meta.append(el("span", { class: "chip chat-classify-chip" }, icon("folder"), el("span", { text: bName })));
      }
      if (payload.status) {
        const statusLabels = { active: "Actif", on_hold: "En pause", done: "Terminé", dropped: "Abandonné" };
        meta.append(
          el(
            "span",
            { class: "status-chip", "data-status": payload.status },
            el("span", { class: "status-dot" }),
            el("span", { text: statusLabels[payload.status] ?? payload.status }),
          ),
        );
      }
      if (payload.pin) {
        meta.append(el("span", { class: "chip chat-classify-chip" }, icon("pin"), el("span", { text: "Épingler" })));
      }
      if (Array.isArray(payload.links)) {
        for (const link of payload.links) {
          meta.append(noteChip(link));
        }
      }
      if (meta.childNodes.length) card.append(meta);
    }

    const primaryLabels = {
      edit_note: "Appliquer",
      insert_snippet: "Insérer",
      create_note: "Créer la note",
      create_board: "Créer le board",
      classify_note: "Appliquer",
    };

    const actions = el(
      "div",
      { class: "chat-proposal-actions" },
      el(
        "button",
        {
          type: "button",
          class: "btn btn-primary btn-sm chat-proposal-apply",
          text: primaryLabels[proposal.kind] ?? "Appliquer",
          onclick: () => applyProposal(proposal, card),
        },
      ),
      el(
        "button",
        {
          type: "button",
          class: "btn btn-secondary btn-sm",
          text: "Ignorer",
          onclick: () => {
            chat.proposalStates.set(propId, "ignored");
            renderMessages();
          },
        },
      ),
    );
    card.append(actions);
  }

  return card;
}
