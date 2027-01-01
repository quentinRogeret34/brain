# Changelog

## 0.22.3 - 2027-01-01

- Éditeur : les `**` ne restent plus affichés autour d'un gras qui contient de l'italique, un lien ou un rappel. Même correction dans les tableaux et le chat.
- Éditeur : les `_` de `_italique_` et de `__gras__` sont masqués, comme les `*`.

## 0.22.2 - 2026-12-31

- Éditeur : un clic sous un tableau, un diagramme ou un dessin place le curseur au bon endroit. Il tombait plus bas, un peu plus à chaque bloc.

## 0.22.1 - 2026-12-29

- Images : celles qui arrivent par la synchronisation s'affichent dans la note déjà ouverte. Il fallait la rouvrir.

## 0.22.0 - 2026-12-29

- Extension Chrome (Mac) : enregistre la page ouverte dans Brain, avec un commentaire et le texte sélectionné, même quand l'app est fermée. La page devient une note du board « Liens » et se retrouve avec ⌘K. Coche « Privée » pour qu'elle ne parte jamais vers l'IA. Pour l'installer, suis le README.
- Liens enregistrés : le bouton « Résumer » ajoute un résumé IA en haut de la note.
- Une note créée par un agent ou par l'extension est indexée dès que Brain la voit, sans attendre le prochain démarrage.

## 0.21.0 - 2026-12-27

- Images : celles qui se suivent dans une note s'affichent côte à côte quand leur largeur le permet. Une image large garde sa ligne. Écris un texte entre deux images pour les séparer.
- Menu : le bouton « + » qui crée un board est maintenant sur la ligne « Sans board ». La liste des boards remonte d'autant.

## 0.20.0 - 2026-12-27

- Chat : le bandeau des agents disparaît. Tape `@` pour en appeler un : `@Rédacteur`, `@Recherche`, `@Mermaid`, `@Classifieur` ou `@Coach`. L'agent répond à ce message, puis le chat reprend la main.
- Chat : l'assistant sait quelles notes il a déjà créées ou modifiées dans la conversation. Il les complète au lieu d'en créer une deuxième.
- Chat : une proposition validée ou ignorée le reste après un redémarrage. Celles d'avant cette version peuvent encore s'afficher comme à valider.
- Coach : il peut maintenant préparer un changement dans une note quand tu le demandes.
- Images : clique sur une image pour la voir en grand, avec zoom et déplacement. « Modifier » ou ⌥ clic affiche son Markdown.

## 0.19.0 - 2026-12-27

- Images : colle-les ou glisse-les dans une note, elles s'affichent en place. Clique sur une image pour modifier ou supprimer son Markdown.
- Fichiers : un PDF, un son ou une vidéo devient une pastille. Clique dessus pour en enregistrer une copie. 10 Mo maximum par fichier.
- Les images et les fichiers sont copiés dans Brain, donc visibles hors ligne. Ils suivent la synchronisation, sauf avec un Gist GitHub, et la sauvegarde les contient. Mets Brain à jour sur tous tes appareils pour les voir partout.
- Un fichier retiré de tes notes reste dans ton espace de synchronisation.
- Agents MCP : `add_attachment` ajoute une image ou un fichier à une note, `read_attachment` le relit.
- Images du web (`![nom](https://...)`) : elles s'affichent dans la note. Dans une note privée, rien n'est chargé, pas même la miniature.
- Tableaux : une note qui commence par un tableau s'affiche bien quand tu l'ouvres depuis un lien.

## 0.18.0 - 2026-12-27

- Tableaux : clique sur une cellule et écris dedans, sans passer par le Markdown. Tab va à la cellule suivante, Entrée à celle du dessous, et une ligne s'ajoute quand tu arrives à la fin. `/Tableau` crée un tableau prêt à remplir.
- Tableaux : le bouton « Modifier en Markdown » au-dessus du tableau montre le texte brut, pour ajouter une colonne ou supprimer une ligne.
- Listes de notes : les liens web s'affichent en pastilles cliquables, comme dans la note. Rien n'est chargé depuis la liste.

## 0.17.0 - 2026-12-26

- Thème « Personnalisé » : choisis un fond et une couleur d'accent, Brain en déduit toutes les autres. Une couleur trop peu lisible est ajustée.
- Notes : « Sans statut » disparaît de la barre du haut, sur Mac comme sur iPhone. Le statut s'affiche seulement quand la note en a un. Pour le définir, ouvre le menu « ... » de la note.
- Thèmes Papier et Graphite : sur un Mac en mode sombre, les couleurs d'alerte et d'IA sont maintenant celles du thème choisi.
- Rappels : `@rappel(dans 2 heures)` et `@rappel(tous les mois)` sont reconnus dans la note.
- Agents MCP : quand un agent modifie une note, l'ancien texte est gardé dans ses révisions.
- Agents MCP : une note privée ne peut plus être liée par un agent, ni ses rappels terminés ou repoussés. Les tâches d'une note du jour privée ne sont plus recopiées au lendemain par un agent.
- Plus rapide avec beaucoup de notes : seules les notes modifiées sont relues, et une synchronisation ne bloque plus la fenêtre.
- Notes : tes derniers mots ne sont plus perdus si tu quittes la note pendant un enregistrement.
- Le board affiché dans la note se met à jour quand tu la déplaces ou que tu supprimes son board.

## 0.16.0 - 2026-12-26

- Notes : un lien web devient une pastille cliquable, avec l'icône et le titre de la page. Survole-la pour voir l'image et la description. ⌥ clic pour modifier l'adresse.
- `[texte](adresse)` s'affiche aussi en pastille, avec ton texte.
- Pour afficher l'aperçu, Brain charge la page du lien. Rien n'est chargé pour une note privée si le lien n'a jamais été consulté, ni pour une adresse de ton réseau local.

## 0.15.0 - 2026-12-25

- Modèles de boards : le « + » de la barre latérale propose dix modèles, déjà remplis de notes. « Projet dev » crée des sous-boards Bugs, Idées, Plans et Specs. Il y a aussi Suivi de projet, Notes perso, Courses et repas, Voyage, Cours et révisions, Recherche d'emploi, Lectures et films, Objectifs et habitudes, Maison.
- Modèles de notes : une note vide propose vingt modèles, qui disparaissent dès que tu écris. Ingénierie (Bug, Plan, Specs...), Agents IA (Mission d'agent, Contexte projet, Prompt, Skill, Fiche d'agent, Passation, Évaluation) et Quotidien (Réunion, Recette, Voyage...).
- Barre latérale : un clic droit sur un board ouvre son menu, avec « Nouvelle note » en premier. Avant, macOS affichait « Reload ».
- Tâches : une case à cocher sans texte n'apparaît plus dans la liste.

## 0.14.1 - 2026-12-24

- « Connecteurs » a sa place dans la barre latérale, au-dessus de Réglages. Tes agendas et tes outils sont à un clic, sur Mac comme sur iPhone.
- Notes : le rond animé des notes proches disparaît, on aurait dit un chargement sans fin. Le point bleu sur l'étoile « Contexte IA » suffit.
- Réglages > Intégrations : une commande à copier pour chaque agent (Claude Code, Codex, Gemini CLI, Antigravity, OpenCode, VS Code). Claude Code et Gemini CLI voient maintenant Brain dans tous tes dossiers, plus seulement dans celui où tu lances la commande.

## 0.14.0 - 2026-12-24

- Mode vocal : parle à Brain avec Voxtral, la voix de Mistral, grâce à ta clé OpenRouter. Il comprend mieux et répond avec une voix naturelle. Whisper, qui n'envoie rien, reste au choix dans Réglages > IA & Modèles.
- Mode vocal : demande « ajoute du lait à ma liste de courses », Brain te montre le changement et attend ton « oui ». « Annule » revient en arrière.
- iPhone : le mode vocal arrive, avec Voxtral. La dictée du bouton micro ne change pas tant que tu ne l'as pas activé.
- Agendas : connecte l'app Calendrier de ton appareil, Google Agenda, iCloud, Outlook ou n'importe quel lien iCal dans Réglages > Intégrations > Connecteurs externes. Brain lit tes réunions sans rien y changer.
- Accueil : tes réunions sont à leur heure, avec un bouton « Rejoindre » pour la visio. Clique sur une réunion pour prendre des notes : la date, le lieu et les participants sont déjà remplis.
- Chat et mode vocal : demande « qu'est-ce que j'ai demain ? ».
- Les liens externes du chat et des connecteurs s'ouvrent dans ton navigateur. Avant, un clic ne faisait rien.
- Chat : le nombre de rappels trouvés par un agent s'affiche correctement.
- Réglages, Connecteurs et Explorer : plus de contour vert autour d'un bouton à l'ouverture, ni autour d'une liste quand tu cliques dessus.
- Notes : les signes de mise en forme (`#`, `**`) n'apparaissent que pendant que tu écris, plus à la simple lecture.
- « Contexte détecté par l'IA » ne propose plus une note que tu cites déjà.
- Chat : les tableaux s'affichent comme des tableaux.
- iPhone tenu droit : les listes `/` et `[[` s'ouvrent au-dessus du clavier, et le dernier message du chat reste visible quand tu écris.
- iPhone : toucher à côté d'un menu le ferme, sans déclencher ce qui est dessous.
- iPhone en paysage : la caméra et l'heure ne cachent plus rien, les textes gardent leur taille, et tu accèdes aux boards et aux réglages.
- iPhone : l'éditeur de diagramme, la recherche et la note du jour tiennent dans l'écran, même sur un petit modèle.

## 0.13.1 - 2026-12-24

- « Contexte détecté par l'IA » : un titre long se coupe avec « … » au lieu de passer sous les boutons.
- Même correction dans les rappels de « Tâches » et dans « Explorer » sur iPhone.
- Sécurité : les composants de l'éditeur et des dessins sont à jour.

## 0.13.0 - 2026-12-24

- Chat : une note mentionnée devient une pastille avec une coche dès que Brain l'a trouvée, pendant que tu écris et dans la conversation. Un titre qui ne correspond à aucune note reste entre crochets.
- Chat : l'app ne se bloque plus quand une réponse contient certains blocs de code ou un titre vide.
- Chat : arrêter une réponse arrête aussi le CLI sur ton Mac, et deux réponses ne se mélangent plus.
- Synchronisation : quand une note a changé sur deux appareils, la version écartée est gardée dans son historique. Rien n'est envoyé si rien n'a changé, et le curseur ne saute plus dans la note ouverte.
- iPhone : ta dernière modification part à la synchronisation quand tu quittes l'app, et l'app se synchronise à son retour.
- Mac et Linux : quitter Brain juste après avoir écrit ne perd plus la dernière modification. L'app démarre aussi quand son raccourci de capture est déjà pris par une autre app.
- Listes : tu retrouves ta position en revenant d'une note ou après une action.
- Plus rapide avec beaucoup de notes : ouverture d'une note, « Toutes les notes », recherche par titre et synchronisation.
- Sécurité : les dessins reçus par la synchronisation sont nettoyés avant l'affichage, et l'app n'exécute que son propre code.
- Les erreurs de l'app sont écrites dans `brain.log`, dans son dossier de journaux.

## 0.12.3 - 2026-12-23

- Clic droit sur une note, dans la barre latérale, une liste ou l'accueil : son menu s'ouvre, avec « Copier le lien ».
- Colle ce lien dans le chat pour parler de la note : elle est jointe à la conversation. Écrire `[[Titre]]` marche aussi. Dans une autre note, il crée un lien.

## 0.12.2 - 2026-12-23

- Le chat crée des boards : demande « dans Recherche, fais un board IA et une note », vérifie la carte, puis valide. Le board et la note sont créés ensemble.
- La carte d'une note proposée indique le board où elle sera rangée.

## 0.12.1 - 2026-12-23

- Chat avec Antigravity (`agy`) : la réponse s'affiche de nouveau. `agy` s'arrêtait sans rien dire quand il voulait utiliser un outil.
- Avec un CLI, une réponse vide affiche maintenant une erreur dans le chat.

## 0.12.0 - 2026-12-23

- Accueil : tes tâches ouvertes ont leur propre partie, « Tâches », sous les rappels du jour.
- Mac et Linux : le champ « Noter / Demander » de l'accueil laisse la place à un bouton micro en bas à droite, comme sur iPhone. Il ouvre le mode vocal, pour prendre une note, créer un rappel ou questionner tes notes.

## 0.11.0 - 2026-12-22

- Nouvel accueil, sur Mac, Linux et iPhone. D'un côté ta journée : la semaine, tes rappels à leur heure, tes tâches ouvertes et « Préparer demain ». De l'autre ta mémoire : trois notes utiles aujourd'hui, avec la raison, puis tes dernières notes.
- Mac et Linux : un champ en haut de l'accueil pour écrire dans la note du jour. « Rappelle-moi d'appeler Paul demain à 9h » crée le rappel.
- Le même champ interroge tes notes : choisis « Demander » et pose ta question. La réponse cite ses sources, les passages retrouvés s'affichent à côté, et tu peux la garder dans une note ou continuer dans le chat. Sans IA, les passages s'affichent quand même.
- Touche un jour de la semaine pour voir ses rappels et les notes écrites ce jour-là.
- La liste complète, avec le tri et les filtres, est dans « Toutes les notes », depuis l'accueil ou la recherche.
- Les révisions du jour se notent directement depuis l'accueil.

## 0.10.0 - 2026-12-22

- iPhone : touche un diagramme Mermaid pour l'ouvrir en plein écran. Pince pour zoomer, glisse pour te déplacer, touche deux fois pour zoomer ou revoir le diagramme entier. « Modifier » ouvre l'éditeur.
- Menu plus court, pour laisser la place aux boards : la synchronisation, les connecteurs et la visite guidée sont maintenant dans Réglages.
- Mac et Linux : le tri des notes tient dans une icône, comme sur iPhone.
- Accueil : la carte « Préparer ta journée de demain » n'est plus entourée d'un cadre gris.

## 0.9.0 - 2026-12-22

- Le chat peut modifier tes notes, y compris avec Claude Code et les autres CLI : demande « mets-le dans la note », vérifie la carte, puis valide. Le changement s'annule d'un clic.
- Avec un CLI, le chat lit la note ouverte jusqu'à 40 000 caractères, contre 6 000 avant.
- Mac et Linux : un curseur règle la largeur des pages, dans le menu « ... » d'une note ou dans Réglages > Apparence.
- Arborescence des boards plus claire : icônes, traits de niveau et une seule ligne en surbrillance. Dans une note, le chemin des boards parents s'affiche en haut et chaque board s'ouvre d'un clic.
- Blocs de code en couleurs avec la police Geist Mono Highlight. Réglages > Apparence permet de revenir à la police du système.

## 0.8.1 - 2026-12-22

- iPhone : en-tête plus court, avec la vue et le tri dans un seul menu, et des filtres plus légers qui indiquent le nombre de notes.
- Synchronisation : une note supprimée définitivement ou un board supprimé ne revient plus depuis un autre appareil. Tous les appareils doivent être à jour.
- iPhone : plus de réglages réservés à l'ordinateur (Claude Code et autres CLI, Git local, serveurs MCP à lancer, raccourcis clavier).
- Un deuxième appui sur le bouton d'un menu le referme.
- Messages de l'app plus clairs : une icône, le détail sur une deuxième ligne, et un nouveau message remplace le précédent au lieu de s'empiler.

## 0.8.0 - 2026-12-22

- Boards en arborescence : déplie un board dans le menu pour voir ses notes, crée des sous-boards et range un board dans un autre.
- Mac et Linux : le menu se réduit à une colonne d'icônes (⌘ \), et l'app s'en souvient.

## 0.7.0 - 2026-12-22

- Listes de notes plus compactes : l'aperçu tient sur une ligne et ne répète plus le titre.
- iPhone : glisse une note vers la gauche pour la mettre à la corbeille, vers la droite pour l'épingler ; un appui long ouvre ses actions. Dans une note, glisse depuis le bord gauche pour revenir.
- iPhone : filtres en haut de l'accueil pour passer d'un board à l'autre, ou voir les notes épinglées.
- Dictée et mode vocal : une onde suit ta voix, avec la durée de la note en cours.

## 0.6.0 - 2026-12-22

**Mac et Linux**
- **Mode vocal** (⌘⇧J) : prends des notes, programme des rappels et questionne tes notes sans toucher au clavier. Brain répond à voix haute. La transcription se fait sur ta machine, avec un modèle à télécharger au premier usage.

## 0.5.0 - 2026-12-22

Brain sur iPhone, versions Linux, et une passe complète sur l'interface du Mac.

**iPhone**
- **App iOS** : l'app complète avec un menu du bas en pilule, à compiler depuis les sources. La connexion de synchronisation se transfère depuis le Mac.
- **Notes vocales** : dicte une note ou un rappel (« rappelle-moi demain à 9h de... »), Brain en tire le texte, la date et la récurrence.
- **Rappels natifs** : les notifications arrivent même quand l'app est fermée.

**Linux**
- Paquets AppImage et `.deb`.

**Écrire et capturer**
- Les tableaux Markdown s'affichent en vrais tableaux et repassent en texte quand tu y places le curseur.
- La capture rapide reconnaît « rappelle-moi demain 9h de... » et propose le rappel. Elle suit le thème choisi.
- Barre de note allégée : les actions rares sont dans un menu « ... », et elle s'adapte quand le chat ou le panneau sont ouverts.
- « Liées » montre aussi les liens `[[...]]`, dans les deux sens.

**Organiser et retrouver**
- Les boards se renomment, et le nouveau nom se synchronise. Toutes les machines doivent être en 0.5.0.
- « À réviser » ne contient plus que les notes que tu y ajoutes, et reste replié au-dessus des notes.
- La recherche classe d'abord les notes dont le titre correspond, et cherche partout même depuis un board.
- Dans une liste, ⌘ clic ouvre un nouvel onglet ; ⌥ clic et ⇧ clic sélectionnent.

**Interface**
- Menus macOS en français, avec Fichier, Présentation et Aide.
- Un seul bouton « Nouvelle note », en haut, toujours visible.
- Cartes Kanban utilisables au clavier, meilleurs contrastes en thème clair, barre latérale lisible dans une petite fenêtre.

**Corrections**
- Échap ferme bien la visite, la sélection et le chat quand une liste est affichée.
- ⌘1 à ⌘4 fonctionnent sur un clavier AZERTY.
- « Annuler » dans les Réglages rétablit le thème.
- Le titre d'un board n'est plus écrasé dans une petite fenêtre, et celui d'une note n'est plus coupé quand la colonne rétrécit.

## 0.4.0 - 2026-12-21

Connexion Google Drive en 1 clic et site officiel.

- **Google Drive en 1 clic** : dans Réglages > Synchronisation, la carte « Google Drive » et le bouton « Se connecter avec Google » ouvrent le navigateur, tu autorises l'accès et Brain enregistre le jeton dans le trousseau, renouvelé automatiquement (OAuth avec PKCE sur `127.0.0.1`). Plus besoin d'OAuth Playground ni de copier un jeton à la main. Accès limité au dossier caché de Brain (`drive.appdata`).
- **Site brain.qrogeret.xyz** : page d'accueil avec les captures de l'app et politique de confidentialité, qui détaille notamment l'usage de Google Drive.

## 0.3.0 - 2026-12-21

Rappels avec notifications macOS, rituel « Préparer demain », nouveaux Réglages en sections et Synchronisation interactive 1-clic.

- **Rappels inline & notes (`@rappel(...)`)** : pose un rappel dans n'importe quelle note ou tâche (`@rappel(demain 9h)`, `@rappel(2026-12-22 18:30 | daily)`, `/rappel`, capture rapide `⌘⇧Espace`) ou sur une note entière via la cloche de la barre d'outils. Rendu en pastille cliquable dans CodeMirror, autocomplétion naturelle en français, et récurrences (`daily`, `weekdays`, `weekly`, `monthly`).
- **Notifications macOS & barre de menus** : notifications système natives via `tauri-plugin-notification` avec boucle de fond, icône discrète dans la barre de menus (fermer la fenêtre garde Brain actif pour les rappels), bandeau d'accueil, vue Tâches groupée (`En retard` / `Aujourd'hui` / `À venir`), actions rapides (`Fait` qui coche aussi `- [x]`, `Reporter`, `Ignorer`).
- **Rituel « Préparer demain »** : notification quotidienne configurable (heure, jours ouvrés), ouverture directe de la note du lendemain et report en 1 clic des tâches `- [ ]` non terminées d'aujourd'hui.
- **Refonte des Réglages (`⌘,`)** : nouvelle interface à 2 colonnes organisée en 6 sections (Apparence, Rappels, IA & Modèles, Synchronisation, Intégrations, Application) avec ouverture contextuelle, badges des CLIs locaux détectés et interrupteurs natifs.
- **Synchronisation interactive 1-clic** : détection automatique d'iCloud Drive, Dropbox, Google Drive Bureau, OneDrive et **GitHub Gist privé** (via `gh` CLI sans clé), sélecteur natif Finder + Ouvrir dans le Finder, presets S3/WebDAV, synchronisation automatique silencieuse et Export/Import de sauvegarde `.json`.
- **MCP & Agents IA** : 5 nouveaux outils MCP (`list_reminders`, `add_reminder`, `complete_reminder`, `snooze_reminder`, `prepare_tomorrow`) et accès aux rappels dans le Chat IA.

## 0.2.1 - 2026-12-21

- **Mises à jour in-app** : Brain vérifie les nouvelles versions au lancement et propose de les installer puis redémarre, sans repasser par le `.dmg` (Réglages > Mises à jour pour vérifier à la main). Paquets signés par l'updater Tauri.
- **Correctif « Brain est endommagé »** : l'app est désormais signée ad-hoc ; macOS propose « Ouvrir quand même » au premier lancement au lieu de refuser l'app.

## 0.2.0 - 2026-12-20

Connecteurs 1-clic, mentions `@` en pastilles et CLIs IA locaux.

- **CLIs IA locaux dans le Chat (sans clé API)** : détection et streaming natif pour Claude Code (`claude`), Antigravity (`agy`), Gemini CLI (`gemini`) et Codex CLI (`codex`), avec mode Auto priorisant les CLIs installés et sélecteur rapide avec logos de marque.
- **Catalogue de connecteurs « 1-clic »** : 8 connecteurs natifs avec logos de marque (GitHub avec détection auto `gh`, GitLab, Git Local hors ligne, Google Drive, Notion, Linear, Jira, Fichiers & Médias locaux) + 6 presets MCP 1-clic (Figma, Slack, Sentry, PostgreSQL, Playwright, Brave Search), secrets stockés exclusivement dans le trousseau système.
- **Explorateur & Mentions `@` unifiées** : autocomplétion `@` dans l'éditeur Markdown (`@commit:`, `@branch:`, `@repo:`, `@pr:`, `@issue:`, `@doc:`, `@image:`) et le Chat IA.
- **Pastilles de mentions adaptées par connecteur** : rendu inline cliquable dans CodeMirror et le Chat avec logo de marque, badge monospace pour SHA / PR / clés ticket (`ENG-42`, `BRAIN-108`), aperçu miniature pour les images et édition du Markdown brut via `⌥Clic` ou au clavier.
- **Correctifs UI** : ouverture automatique vers le haut des menus déroulants proches du bas de fenêtre (sélecteur de moteur Chat) et nettoyage de l'état vide du Chat.

## 0.1.0 - 2026-12-20

Première version.

- Notes Markdown avec éditeur CodeMirror : commandes `/`, barre de format, cases à cocher, liens `[[ ]]`, rétroliens, mentions non liées, aperçu au survol.
- Note du jour, capture rapide globale (⌘⇧Espace), historique des versions, notes privées, révision espacée.
- Boards en liste, Kanban et canvas (sections, sous-boards, guides, minimap, export PNG et JSON Canvas), épingles, statuts, vue Tâches, sélection multiple, corbeille.
- Recherche hybride ⌘K (FTS5 + embeddings OpenRouter), notes proches avec raisons, suggestions à lier ou ignorer, exploration.
- Diagrammes Mermaid (11 modèles, éditeur à aperçu, export SVG / PNG) et dessins Excalidraw hors ligne.
- Chat & Agents (⌘J) : chat sur les notes, rédacteur, recherche web, Mermaid, classifieur, coach cognitif.
- Serveur MCP `brain-mcp` (12 outils) et client MCP (stdio et Streamable HTTP).
- Synchronisation : dossier local, S3, WebDAV, Google Drive.
- Thèmes Système, Papier, Graphite, Nuit ; panneau latéral, onglets, mode focus, visite guidée.
