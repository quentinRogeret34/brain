import { openChat } from "../chat/panel.js";
import { call } from "../core/backend.js";
import { el, icon } from "../core/dom.js";
import { UNTITLED } from "../core/state.js";
import { toast } from "../core/toast.js";
import { openNote } from "./note.js";

/** What can be done with a note to review. `onDone` runs once the note is no longer due. */
export function reviewActions(item, onDone) {
  return el(
    "div",
    { class: "review-actions" },
    el(
      "div",
      { class: "review-ratings", role: "group", "aria-label": "Évaluer la mémorisation" },
      ratingButton(item, "again", "À revoir", onDone),
      ratingButton(item, "good", "Bien", onDone),
      ratingButton(item, "easy", "Facile", onDone),
    ),
    el(
      "button",
      {
        type: "button",
        class: "btn btn-sm review-coach-btn",
        title: "Lancer une session de rappel actif avec le Coach",
        onclick: async () => {
          await openNote(item.id);
          openChat({
            agent: "coach",
            prompt: "Pose-moi une question de rappel actif sur cette note sans me donner la réponse.",
          });
        },
      },
      icon("sparkles"),
      el("span", { text: "Coach" }),
    ),
    el(
      "button",
      {
        type: "button",
        class: "icon-btn icon-btn-sm",
        title: "Retirer des révisions",
        "aria-label": `Retirer ${item.title || UNTITLED} des révisions`,
        onclick: async () => {
          await call("set_review", { id: item.id, enabled: false });
          toast("Retirée des révisions");
          onDone();
        },
      },
      icon("x"),
    ),
  );
}

function ratingButton(item, rating, label, onDone) {
  return el("button", {
    type: "button",
    class: `review-rate-btn is-${rating}`,
    text: label,
    onclick: async () => {
      await call("mark_reviewed", { id: item.id, rating });
      toast(
        rating === "again"
          ? "Programmée pour demain"
          : rating === "easy"
            ? "Bien ancrée · prochain rappel espacé"
            : "Révision enregistrée",
      );
      onDone();
    },
  });
}
