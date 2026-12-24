export const DEFAULT_AGENTS = [
  {
    id: "chat",
    label: "Chat",
    description: "Interroge tes notes avec citations [[Titre]].",
    placeholder: "Pose une question sur tes notes...",
    supports_web: false,
  },
  {
    id: "redacteur",
    label: "Rédacteur",
    description: "Reformule, structure ou améliore la note active via proposition.",
    placeholder: "Comment améliorer ou structurer cette note ?",
    supports_web: false,
  },
  {
    id: "recherche",
    label: "Recherche",
    description: "Cherche sur le web et propose une note sourcée reliée à ton savoir.",
    placeholder: "Quel sujet explorer sur le web ?",
    supports_web: true,
  },
  {
    id: "mermaid",
    label: "Mermaid",
    description: "Crée ou corrige des diagrammes Mermaid prêts à insérer.",
    placeholder: "Décris le diagramme à générer...",
    supports_web: false,
  },
  {
    id: "classifieur",
    label: "Classifieur",
    description: "Propose un board, un statut et des liens [[ ]] sans rien modifier seul.",
    placeholder: "Analyse cette note et propose son classement...",
    supports_web: false,
  },
  {
    id: "coach",
    label: "Coach",
    description: "Rappel actif et interrogation élaborative pour ancrer tes idées.",
    placeholder: "Demande des questions pour tester ta compréhension...",
    supports_web: false,
  },
];

export const AGENT_STARTERS = {
  chat: [
    "Résume les points clés de ce contexte",
    "Quelles notes sont liées à cette idée ?",
    "Quelles contradictions ou angles morts vois-tu ?",
  ],
  redacteur: [
    "Clarifie et structure cette note avec des titres",
    "Rends le style plus concis sans perdre d'idées",
    "Extrais les actions concrètes en liste de tâches",
  ],
  recherche: [
    "Fais une synthèse sourcée sur ce sujet",
    "Compare les meilleures approches actuelles",
    "Trouve des références clés à relier à mes notes",
  ],
  mermaid: [
    "Transforme cette note en organigramme Mermaid",
    "Dessine un diagramme de séquence de ce flux",
    "Crée une carte mentale des concepts clés",
  ],
  classifieur: [
    "Propose le meilleur board, statut et liens [[ ]]",
    "Quelles notes existantes devrais-je lier ici ?",
    "Dois-je épingler ou découper cette note ?",
  ],
  coach: [
    "Pose-moi 3 questions de rappel actif",
    "Trouve les failles de mon raisonnement",
    "Fais-moi reformuler l'idée principale avec mes mots",
  ],
};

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
