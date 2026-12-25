import { NOTE_TEMPLATES } from "../note/templates.js";

const { bug, idea, plan, specs, meeting, project, shopping, weekly, reading, recipe, trip } = NOTE_TEMPLATES;

/** The first note of each list is the first one shown in the board. */
export const BOARD_TEMPLATES = [
  {
    id: "dev",
    label: "Projet dev",
    icon: "code",
    text: "Sous-boards bugs, idées, plans et specs",
    notes: [{ ...project, status: "active" }],
    boards: [
      { name: "Bugs", notes: [{ ...bug, title: "Bug à décrire" }] },
      { name: "Idées", notes: [{ ...idea, title: "Idée à creuser" }] },
      { name: "Plans", notes: [{ ...plan, title: "Plan de la V1" }] },
      { name: "Specs", notes: [{ ...specs, title: "Specs de la V1" }] },
    ],
  },
  {
    id: "project",
    label: "Suivi de projet",
    icon: "workflow",
    text: "Fiche, tâches, réunions et décisions",
    notes: [
      { ...project, status: "active" },
      { title: "Tâches du projet", body: "## À faire\n\n- [ ] \n\n## En attente\n\n- [ ] \n\n## Plus tard\n\n- [ ] ", status: "active" },
      meeting,
      { title: "Journal des décisions", body: "| Date | Décision | Pourquoi |\n| --- | --- | --- |\n|  |  |  |\n" },
    ],
  },
  {
    id: "personal",
    label: "Notes perso",
    icon: "pencil",
    text: "Idées, journal et choses à retenir",
    notes: [
      { title: "Idées en vrac", body: "- " },
      { title: "Journal", body: "## Aujourd'hui\n\n**Humeur** : \n\n**Trois bonnes choses** :\n\n1. \n2. \n3. " },
      { title: "À retenir", body: "## Adresses\n\n- \n\n## Dates\n\n- \n\n## Bons plans\n\n- " },
    ],
  },
  {
    id: "shopping",
    label: "Courses et repas",
    icon: "square-check",
    text: "Liste par rayon, menus et recettes",
    notes: [
      shopping,
      {
        title: "Menus de la semaine",
        body: "| Jour | Midi | Soir |\n| --- | --- | --- |\n| Lundi |  |  |\n| Mardi |  |  |\n| Mercredi |  |  |\n| Jeudi |  |  |\n| Vendredi |  |  |\n| Samedi |  |  |\n| Dimanche |  |  |\n",
      },
      recipe,
    ],
  },
  {
    id: "trip",
    label: "Voyage",
    icon: "compass",
    text: "Programme, valise et budget",
    notes: [
      { ...trip, title: "Programme du voyage" },
      { title: "Valise", body: "## Papiers\n\n- [ ] \n\n## Vêtements\n\n- [ ] \n\n## Toilette\n\n- [ ] \n\n## Électronique\n\n- [ ] " },
      { title: "Budget du voyage", body: "| Poste | Prévu | Dépensé |\n| --- | --- | --- |\n| Transport |  |  |\n| Logement |  |  |\n| Repas |  |  |\n| Activités |  |  |\n" },
    ],
  },
  {
    id: "study",
    label: "Cours et révisions",
    icon: "layers",
    text: "Prise de notes, fiches et examens",
    notes: [
      { title: "Notes de cours", body: "**Matière** : \n**Date** : \n\n## Points clés\n\n- \n\n## Détails\n\n\n\n## Questions à poser\n\n- " },
      { title: "Fiche de révision", body: "## Définitions\n\n- \n\n## À savoir par cœur\n\n- \n\n## Pièges\n\n- " },
      { title: "Calendrier des examens", body: "| Date | Matière | À réviser |\n| --- | --- | --- |\n|  |  |  |\n" },
    ],
  },
  {
    id: "job",
    label: "Recherche d'emploi",
    icon: "send",
    text: "Candidatures, entretiens et contacts",
    notes: [
      { title: "Suivi des candidatures", body: "| Entreprise | Poste | Envoyée le | Réponse |\n| --- | --- | --- | --- |\n|  |  |  |  |\n", status: "active" },
      { title: "Préparer un entretien", body: "**Entreprise** : \n**Poste** : \n\n## Ce que je sais d'eux\n\n- \n\n## Mes exemples à raconter\n\n- \n\n## Mes questions\n\n- " },
      { title: "Contacts", body: "| Nom | Entreprise | Dernier échange |\n| --- | --- | --- |\n|  |  |  |\n" },
    ],
  },
  {
    id: "culture",
    label: "Lectures et films",
    icon: "quote",
    text: "À découvrir, avis et citations",
    notes: [
      { title: "À lire, à voir", body: "## Livres\n\n- [ ] \n\n## Films\n\n- [ ] \n\n## Séries\n\n- [ ] " },
      reading,
      { title: "Citations", body: "> " },
    ],
  },
  {
    id: "goals",
    label: "Objectifs et habitudes",
    icon: "check-circle",
    text: "Cap de l'année, suivi et bilans",
    notes: [
      { title: "Mes objectifs", body: "## Cette année\n\n1. \n2. \n3. \n\n## Ce trimestre\n\n- [ ] \n\n## Pourquoi c'est important\n\n" },
      {
        title: "Suivi des habitudes",
        body: "| Habitude | L | M | M | J | V | S | D |\n| --- | --- | --- | --- | --- | --- | --- | --- |\n|  |  |  |  |  |  |  |  |\n",
      },
      weekly,
    ],
  },
  {
    id: "home",
    label: "Maison",
    icon: "home",
    text: "Travaux, entretien et contrats",
    notes: [
      { title: "Travaux et réparations", body: "## Urgent\n\n- [ ] \n\n## À prévoir\n\n- [ ] \n\n## Devis\n\n| Artisan | Travaux | Prix |\n| --- | --- | --- |\n|  |  |  |\n" },
      { title: "Entretien", body: "## Chaque mois\n\n- \n\n## Chaque année\n\n- Chaudière : \n- Détecteurs de fumée : " },
      { title: "Contrats et abonnements", body: "| Contrat | Prix | Échéance |\n| --- | --- | --- |\n| Assurance |  |  |\n| Énergie |  |  |\n| Internet |  |  |\n" },
    ],
  },
];
