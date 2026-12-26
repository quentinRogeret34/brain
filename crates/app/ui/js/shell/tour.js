import { $, el } from "../core/dom.js";
import { go } from "../core/routes.js";
import { state } from "../core/state.js";
import { toggleSidebar } from "./sidebar.js";

const TOUR_KEY = "brain.tour.done";
export let tourStep = -1;

const TOUR = [
  {
    target: "#feed-new",
    title: "Capture une idée",
    text: "Une note par idée. Elle s'enregistre toute seule pendant que tu écris.",
  },
  {
    target: "#add-board",
    title: "Range par boards",
    text: "Crée un board par projet ou par thème, puis déplace tes notes dedans.",
  },
  {
    target: "#nav-search",
    title: "Retrouve tout",
    text: "⌘K ouvre la recherche. Elle combine les mots-clés et le sens de tes notes.",
  },
  {
    target: "#open-settings",
    title: "Active l'IA",
    text: "Ajoute ta clé OpenRouter : Brain repérera les notes proches et te proposera de les lier.",
  },
];

export async function startTour() {
  toggleSidebar(false);
  if (state.view !== "home") await go("home");
  tourStep = 0;
  showTourStep();
}

export function startTourOnce() {
  if (!localStorage.getItem(TOUR_KEY)) startTour();
}

export function showTourStep() {
  document.querySelectorAll(".tour-target").forEach((n) => n.classList.remove("tour-target"));
  const step = TOUR[tourStep];
  const target = $(step.target);
  target.classList.add("tour-target");

  const card = $("#tour");
  $("#tour-progress").replaceChildren(...TOUR.map((_, i) => el("span", { class: i <= tourStep ? "is-done" : "" })));
  $("#tour-title").textContent = step.title;
  $("#tour-text").textContent = step.text;
  $("#tour-next").textContent = tourStep === TOUR.length - 1 ? "Terminer" : "Suivant";
  card.hidden = false;

  const rect = target.getBoundingClientRect();
  const { offsetWidth: width, offsetHeight: height } = card;
  card.classList.remove("arrow-left", "arrow-up");
  if (target.closest(".sidebar")) {
    const top = Math.max(12, Math.min(rect.top + rect.height / 2 - 28, window.innerHeight - height - 12));
    card.style.left = `${rect.right + 16}px`;
    card.style.top = `${top}px`;
    card.style.setProperty("--arrow-y", `${rect.top + rect.height / 2 - top}px`);
    card.classList.add("arrow-left");
  } else {
    const left = Math.max(12, Math.min(rect.left + rect.width / 2 - width / 2, window.innerWidth - width - 12));
    card.style.left = `${left}px`;
    card.style.top = `${rect.bottom + 16}px`;
    card.style.setProperty("--arrow-x", `${rect.left + rect.width / 2 - left}px`);
    card.classList.add("arrow-up");
  }
  $("#tour-next").focus();
}

export function endTour() {
  tourStep = -1;
  $("#tour").hidden = true;
  document.querySelectorAll(".tour-target").forEach((n) => n.classList.remove("tour-target"));
  localStorage.setItem(TOUR_KEY, "1");
}

export function bindTour() {
  $("#start-tour").addEventListener("click", () => {
    $("#settings").close("cancel");
    startTour();
  });
  $("#tour-skip").addEventListener("click", endTour);
  $("#tour-next").addEventListener("click", () => {
    if (tourStep >= TOUR.length - 1) return endTour();
    tourStep += 1;
    showTourStep();
  });
}
