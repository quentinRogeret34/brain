/** Called for one message with @ and their name. Without a name, the chat answers. */
export const AGENTS = [
  { id: "redacteur", label: "Rédacteur", hint: "améliore la note" },
  { id: "recherche", label: "Recherche", hint: "cherche sur le web" },
  { id: "mermaid", label: "Mermaid", hint: "dessine un diagramme" },
  { id: "classifieur", label: "Classifieur", hint: "range la note" },
  { id: "coach", label: "Coach", hint: "te fait réviser" },
];

export const AGENT_MENTION = new RegExp(
  `(?<=^|\\s)@(${AGENTS.flatMap(({ id, label }) => [label, id]).join("|")})(?![\\p{L}\\p{N}_:-])`,
  "giu",
);

const fold = (text) => text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

export const findAgents = (query) => AGENTS.filter(({ label }) => fold(label).startsWith(fold(query)));

/** The agent that a message calls, and what it is asked. */
export function readAgent(text) {
  const [name] = text.match(AGENT_MENTION) ?? [];
  if (!name) return { agent: "chat", question: text };
  const question = text.replace(AGENT_MENTION, "").replace(/ {2,}/g, " ").trim();
  return { agent: AGENTS.find(({ id }) => id === fold(name.slice(1))).id, question: question || text };
}

export const STARTERS = [
  "Résume les points clés de ce contexte",
  "Quelles notes sont liées à cette idée ?",
  "Quelles contradictions ou angles morts vois-tu ?",
];

export const TOOL_LABELS = {
  search_notes: "Recherche dans les notes",
  read_note: "Lecture d'une note",
  list_boards: "Liste des boards",
  get_backlinks: "Rétroliens",
  list_due_reviews: "Notes à réviser",
  web_search: "Recherche web",
  propose_edit: "Proposition d'édition",
  propose_insert: "Proposition d'insertion",
  propose_note: "Proposition de note",
  propose_board: "Proposition de board",
  propose_classify: "Proposition de classement",
};
