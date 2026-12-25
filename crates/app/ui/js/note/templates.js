/** `{date}` in a title becomes the day the note is created. Checkboxes stay empty, so that a template adds nothing to the tasks. */
export const NOTE_TEMPLATES = {
  bug: {
    label: "Bug",
    icon: "alert-circle",
    title: "Bug : ",
    body: "**Gravité** : \n**Version** : \n**Environnement** : \n\n## Étapes pour reproduire\n\n1. \n\n## Résultat attendu\n\n\n\n## Résultat obtenu\n\n\n\n## Logs\n\n```\n\n```\n\n## Cause\n\n\n\n## Correctif\n\n- [ ] \n- [ ] ",
  },
  idea: {
    label: "Idée",
    icon: "sparkles",
    title: "Idée : ",
    body: "## Le problème\n\n\n\n## L'idée\n\n\n\n## Pour qui\n\n- \n\n## Ce qui peut coincer\n\n- \n\n## Le plus petit test possible\n\n- [ ] ",
  },
  plan: {
    label: "Plan",
    icon: "layers",
    title: "Plan : ",
    body: "**Specs liées** : \n\n## Objectif\n\n\n\n## Approche\n\n\n\n## Lots\n\n### Lot 1\n\n- [ ] \n\n### Lot 2\n\n- [ ] \n\n## Fichiers touchés\n\n- \n\n## Risques et retour arrière\n\n- \n\n## Vérification\n\n- [ ] ",
  },
  specs: {
    label: "Specs",
    icon: "code",
    title: "Specs : ",
    body: "## Contexte\n\n\n\n## Objectifs\n\n- \n\n## Hors périmètre\n\n- \n\n## Comportement attendu\n\n\n\n## Données et API\n\n\n\n## Cas limites\n\n- \n\n## Critères d'acceptation\n\n- [ ] \n\n## Questions ouvertes\n\n- ",
  },
  postmortem: {
    label: "Post-mortem",
    icon: "alert",
    title: "Incident du {date}",
    body: "**Durée** : \n**Impact** : \n\n## Chronologie\n\n| Heure | Événement |\n| --- | --- |\n|  |  |\n\n## Cause racine\n\n\n\n## Ce qui a aidé, ce qui a ralenti\n\n- \n\n## Actions\n\n- [ ] ",
  },
  agentTask: {
    label: "Mission d'agent",
    icon: "send",
    title: "Mission : ",
    body: "## Résultat attendu\n\n\n\n## Contexte à lire d'abord\n\n- Notes : \n- Fichiers : \n\n## Contraintes\n\n- À respecter : \n- À ne pas toucher : \n\n## Terminé quand\n\n- [ ] \n- [ ] \n\n## Comment vérifier\n\n```sh\n\n```\n\n## Demander avant de\n\n- ",
  },
  agentContext: {
    label: "Contexte projet",
    icon: "folder",
    title: "Contexte agent : ",
    body: "**Dépôt** : \n**Stack** : \n\n## Le projet en deux phrases\n\n\n\n## Commandes\n\n```sh\n# installer\n\n# lancer\n\n# tester\n\n```\n\n## Où trouver quoi\n\n| Dossier | Rôle |\n| --- | --- |\n|  |  |\n\n## Conventions\n\n- \n\n## Pièges connus\n\n- \n\n## Interdits\n\n- ",
  },
  prompt: {
    label: "Prompt",
    icon: "terminal",
    title: "Prompt : ",
    body: "**Usage** : \n**Modèle testé** : \n\n## Prompt\n\n```\nContexte :\n\nTâche :\n\nContraintes :\n\nFormat de réponse :\n\n```\n\n## Variables\n\n| Variable | Exemple |\n| --- | --- |\n|  |  |\n\n## Exemple de bonne réponse\n\n\n\n## Versions\n\n| Date | Changement | Effet |\n| --- | --- | --- |\n|  |  |  |\n",
  },
  skill: {
    label: "Skill",
    icon: "plug",
    title: "Skill : ",
    body: "## En-tête de SKILL.md\n\n```yaml\n---\nname: \ndescription: \n---\n```\n\n## Quand l'utiliser\n\n- \n\n## Quand ne pas l'utiliser\n\n- \n\n## Étapes\n\n1. \n\n## Scripts et fichiers fournis\n\n- \n\n## Demandes pour la tester\n\n- Doit la déclencher : \n- Ne doit pas la déclencher : ",
  },
  agentProfile: {
    label: "Fiche d'agent",
    icon: "at-sign",
    title: "Agent : ",
    body: "**Rôle** : \n**Modèle** : \n**Déclencheur** : \n\n## Ce qu'il reçoit\n\n- \n\n## Ce qu'il rend\n\n- \n\n## Outils et accès\n\n| Outil ou serveur MCP | Lecture | Écriture |\n| --- | --- | --- |\n|  |  |  |\n\n## Instructions système\n\n```\n\n```\n\n## Limites\n\n- Actions à valider par un humain : \n- Budget ou durée maximum : \n- S'arrêter si : ",
  },
  handoff: {
    label: "Passation",
    icon: "corner-down-left",
    title: "Passation du {date}",
    body: "**Branche** : \n**Mission** : \n\n## Où on en est\n\n\n\n## Fait et vérifié\n\n- \n\n## Fait, pas encore vérifié\n\n- \n\n## Reste à faire\n\n- [ ] \n\n## Décisions prises\n\n- \n\n## Pistes déjà écartées\n\n- \n\n## Prochaine action\n\n",
  },
  evaluation: {
    label: "Évaluation",
    icon: "check-circle",
    title: "Évaluation : ",
    body: "**Agent ou prompt testé** : \n**Modèle** : \n**Seuil de réussite** : \n\n## Cas de test\n\n| Demande | Réponse attendue | Réponse obtenue | Réussi |\n| --- | --- | --- | --- |\n|  |  |  |  |\n\n## Erreurs qui reviennent\n\n- \n\n## Coût et durée\n\n- \n\n## À corriger\n\n- [ ] ",
  },
  meeting: {
    label: "Réunion",
    icon: "message-square",
    title: "Réunion du {date}",
    body: "**Participants** : \n**Objectif** : \n\n## Ordre du jour\n\n- \n\n## Notes\n\n\n\n## Décisions\n\n- \n\n## Actions\n\n- [ ] ",
  },
  project: {
    label: "Fiche projet",
    icon: "workflow",
    title: "Fiche projet",
    body: "**Échéance** : \n**Personnes** : \n\n## Objectif\n\n\n\n## Périmètre\n\n- Inclus : \n- Exclu : \n\n## Étapes\n\n- [ ] \n- [ ] \n- [ ] \n\n## Risques\n\n- \n\n## Liens utiles\n\n- ",
  },
  shopping: {
    label: "Liste de courses",
    icon: "square-check",
    title: "Liste de courses",
    body: "## Fruits et légumes\n\n- [ ] \n\n## Frais\n\n- [ ] \n\n## Épicerie\n\n- [ ] \n\n## Boissons\n\n- [ ] \n\n## Maison et hygiène\n\n- [ ] ",
  },
  decision: {
    label: "Décision",
    icon: "git-branch",
    title: "Décision : ",
    body: "**Date limite** : \n\n## Contexte\n\n\n\n## Options\n\n| Option | Pour | Contre |\n| --- | --- | --- |\n| A |  |  |\n| B |  |  |\n\n## Choix retenu\n\n\n\n## Pourquoi\n\n",
  },
  weekly: {
    label: "Bilan de la semaine",
    icon: "repeat",
    title: "Bilan du {date}",
    body: "## Ce qui a bien marché\n\n- \n\n## Ce qui a coincé\n\n- \n\n## Ce que j'ai appris\n\n- \n\n## Priorités de la semaine prochaine\n\n- [ ] \n- [ ] \n- [ ] ",
  },
  reading: {
    label: "Fiche de lecture",
    icon: "quote",
    title: "Lecture : ",
    body: "**Auteur** : \n**Note** : /5\n\n## En une phrase\n\n\n\n## Idées clés\n\n- \n\n## Citations\n\n> \n\n## Ce que j'en fais\n\n- ",
  },
  recipe: {
    label: "Recette",
    icon: "file-text",
    title: "Recette : ",
    body: "**Pour** : 4 personnes\n**Préparation** : \n**Cuisson** : \n\n## Ingrédients\n\n- \n\n## Étapes\n\n1. \n\n## Astuces\n\n- ",
  },
  trip: {
    label: "Voyage",
    icon: "compass",
    title: "Voyage : ",
    body: "**Dates** : \n**Budget** : \n\n## Transport\n\n- \n\n## Logement\n\n- \n\n## Programme\n\n### Jour 1\n\n- \n\n### Jour 2\n\n- \n\n## À réserver\n\n- [ ] ",
  },
};

export const NOTE_TEMPLATE_GROUPS = [
  { label: "Ingénierie", ids: ["bug", "idea", "plan", "specs", "decision", "postmortem"] },
  { label: "Agents IA", ids: ["agentTask", "agentContext", "prompt", "skill", "agentProfile", "handoff", "evaluation"] },
  { label: "Quotidien", ids: ["meeting", "project", "weekly", "shopping", "recipe", "reading", "trip"] },
];

export function fillTemplate({ title, body }, date = new Date()) {
  const day = new Intl.DateTimeFormat("fr", { day: "numeric", month: "long", year: "numeric" }).format(date);
  return { title: title.replace("{date}", day), body };
}
