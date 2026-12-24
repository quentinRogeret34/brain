import { $, el } from "../core/dom.js";

export const DIAGRAM_TEMPLATES = [
  { label: "Organigramme", code: "flowchart TD\n  A[Idée] --> B{Décision}\n  B -->|Oui| C[Action]\n  B -->|Non| D[Plus tard]" },
  { label: "Séquence", code: "sequenceDiagram\n  participant Moi\n  participant Brain\n  Moi->>Brain: Note une idée\n  Brain-->>Moi: Propose des liens" },
  { label: "Carte mentale", code: "mindmap\n  root((Projet))\n    Objectifs\n      Court terme\n      Long terme\n    Risques\n    Idées" },
  { label: "Gantt", code: "gantt\n  title Planning\n  dateFormat YYYY-MM-DD\n  section Phase 1\n  Conception :a1, 2027-01-04, 10d\n  Prototype :after a1, 15d" },
  { label: "Classes", code: "classDiagram\n  class Note {\n    +String titre\n    +lier(Note)\n  }\n  class Board\n  Board \"1\" --> \"*\" Note" },
  { label: "États", code: "stateDiagram-v2\n  [*] --> Brouillon\n  Brouillon --> Actif\n  Actif --> Terminé\n  Terminé --> [*]" },
  { label: "Entités-relations", code: "erDiagram\n  BOARD ||--o{ NOTE : contient\n  NOTE }o--o{ NOTE : lie" },
  { label: "Chronologie", code: "timeline\n  title Projet\n  2026 : Idée : Étude\n  2027 : Prototype : Lancement" },
  { label: "Camembert", code: "pie title Temps passé\n  \"Écriture\" : 45\n  \"Recherche\" : 30\n  \"Réunions\" : 25" },
  {
    label: "Quadrant",
    code: "quadrantChart\n  title Priorités\n  x-axis Faible effort --> Fort effort\n  y-axis Faible impact --> Fort impact\n  quadrant-1 À planifier\n  quadrant-2 À faire\n  quadrant-3 À ignorer\n  quadrant-4 À déléguer\n  Idée A: [0.3, 0.8]\n  Idée B: [0.7, 0.4]",
  },
  { label: "Parcours utilisateur", code: "journey\n  title Capturer une idée\n  section Capture\n    Ouvrir Brain: 5: Moi\n    Écrire: 4: Moi\n  section Relier\n    Voir les suggestions: 5: Moi" },
];

export function fillTemplates() {
  $("#diagram-template").replaceChildren(
    el("option", { value: "", text: "Partir d'un modèle..." }),
    ...DIAGRAM_TEMPLATES.map((template, index) => el("option", { value: String(index), text: template.label })),
  );
}
