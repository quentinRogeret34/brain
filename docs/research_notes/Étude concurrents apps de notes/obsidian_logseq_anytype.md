# Obsidian, Logseq, Anytype - fonctionnalités et design systems (état fin 2026)

Date de recherche : 2026-12-20. Légende : [VÉRIFIÉ] = lu cette session sur la source citée ; [ANTÉRIEUR] = connaissance antérieure (avant 2026), URL officielle citée mais non relue cette session, à revérifier avant publication.

## Obsidian - fonctionnalités (capture, édition, organisation, liens, recherche, IA, sync, plateformes, prix)

### Takeaway
Obsidian reste l'app de notes "fichiers markdown en local" de référence : cœur fermé, mais un écosystème énorme (11 927 plugins, 1 124 thèmes, 1 361 plugins dans la catégorie IA). 2026 a renforcé la couche "base de données sur fichiers" (Bases : vues table/kanban, groupes) et l'automatisation (CLI en 1.12). Pas d'IA native : la recherche sémantique et le "related notes" passent par des plugins communautaires (Smart Connections, Copilot...).

### Cited Findings
**Versions / nouveautés 2026**
- v1.12.0 (10 fév. 2026) : ajout d'une CLI "lets you control Obsidian from your terminal for scripting, automation, and integration" - [Changelog 1.12.0](https://obsidian.md/changelog/2026-02-10-desktop-v1.12.0/) [VÉRIFIÉ]
- v1.12.0 : Bases gagne un bouton de recherche pour filtrer les résultats ; redimensionnement des images en Live Preview par glisser du coin ; backlinks depuis les fichiers Canvas désormais détectés et comptés dans le Graph ; prompt de suppression des pièces jointes lors de la suppression d'une note ; copier/coller dans l'explorateur de fichiers ; commandes "Open vault..." et "Manage vaults" - [Changelog 1.12.0](https://obsidian.md/changelog/2026-02-10-desktop-v1.12.0/) [VÉRIFIÉ]
- v1.12.4 (27 fév. 2026) : import de fichiers dans Bases par drag-and-drop - [Changelog 1.12.4](https://obsidian.md/changelog/2026-02-27-desktop-v1.12.4/) [VÉRIFIÉ via extrait de recherche]
- v1.14.3 (29 sept. 2026) : menu "Group" dans la barre d'outils de Bases (choisir la propriété de regroupement, réordonner/masquer/ajouter des groupes à la main "in any view type") ; suppression de la hauteur fixe des kanban embarqués - [Changelog 1.14.3](https://obsidian.md/changelog/2026-09-29-desktop-v1.14.3/) [VÉRIFIÉ via extrait]
- v1.14.4 (1er oct. 2026) : "Hide column" dans le menu contextuel d'une colonne **kanban** de Bases - [Changelog 1.14.4](https://obsidian.md/changelog/2026-10-01-desktop-v1.14.4/) [VÉRIFIÉ via extrait]
- => En 2026, Bases propose donc des vues kanban natives (avant : plugin communautaire Kanban). Version courante connue : 1.14.x (oct. 2026).

**Organisation / modèle de données**
- Notes = fichiers .md dans un "vault" (dossier) ; propriétés en frontmatter YAML ; tags ; dossiers ; Bases = vues base de données (fichiers .base) sur les propriétés des notes - [Bases docs](https://help.obsidian.md/bases) [ANTÉRIEUR]
- Canvas = format ouvert JSON Canvas (.canvas) pour tableaux blancs infinis (cartes notes, médias, liens, groupes) - [jsoncanvas.org](https://jsoncanvas.org/) [ANTÉRIEUR]

**Liens / graphe**
- Wikilinks `[[...]]`, liens vers blocs `[[note#^id]]` et titres, embeds `![[...]]`, panneau backlinks avec mentions non liées (unlinked mentions), Graph view global et local graph - [Help Obsidian](https://help.obsidian.md/) [ANTÉRIEUR]
- Le CSS reference documente des variables pour les core plugins Canvas, File explorer, Graph, Search - [CSS variables index](https://docs.obsidian.md/Reference/CSS+variables/CSS+variables) [VÉRIFIÉ]

**Capture**
- Daily notes (core plugin), Templates, Web Clipper officiel (extension navigateur, sortie markdown dans le vault) - [obsidian.md/clipper](https://obsidian.md/clipper) [ANTÉRIEUR]
- Images, PDF (lecteur intégré), audio, vidéo affichés/embarqués nativement - [Help - Accepted file formats](https://help.obsidian.md/file-formats) [ANTÉRIEUR]

**Recherche**
- Recherche plein texte core avec opérateurs (path:, file:, tag:, line:, section:, regex) - [Help - Search](https://help.obsidian.md/plugins/search) [ANTÉRIEUR]
- Pas de recherche sémantique native. Plugins : Smart Connections ("a local embedding model powers semantic search", indexation automatique du vault, pas de clé API requise) - [Smart Connections listing](https://community.obsidian.md/plugins/smart-connections) [VÉRIFIÉ via extrait]
- Copilot for Obsidian supporte des embeddings via Ollama (ex. `nomic-embed-text`, `http://localhost:11434`), mais des bugs d'initialisation de DB avec Ollama sont signalés - [GitHub issue Copilot #1684](https://github.com/logancyang/obsidian-copilot/issues/1684); [promptquorum guide 2026](https://www.promptquorum.com/power-local-llm/local-llm-with-obsidian-2026) [VÉRIFIÉ via extraits]
- Autres plugins sémantiques/locaux listés : local-connections, open-connections, semantic-backlinks, smart-second-brain, local-gpt, ollama-assistant, vector-search, vault-llama, qvac-local-ai - [community.obsidian.md](https://community.obsidian.md/plugins/semantic-backlinks) [VÉRIFIÉ via résultats]
- Une revue fin 2026 indique que le chat de Smart Connections a été séparé dans un plugin "Smart Chat", les connexions modèles API étant en "Smart Chat Pro" (payant) - [itsfoss](https://itsfoss.com/obsidian-hybrid-ai-system.md) [extrait, source secondaire, à confirmer]

**IA**
- Aucune IA native dans le cœur. Catégorie "AI" de l'annuaire communautaire : 1 361 plugins ; plugins mis en avant fin 2026 orientés agents (Agent Workbench pour superviser Claude Code, vaultcraft, Read My Draft) - [community.obsidian.md](https://community.obsidian.md/) [VÉRIFIÉ]

**Écosystème**
- 11 927 plugins et 1 124 thèmes communautaires ; l'annuaire a migré de obsidian.md/plugins vers community.obsidian.md (redirection 301) - [community.obsidian.md](https://community.obsidian.md/) [VÉRIFIÉ]

**Sync / stockage / prix (page pricing lue le 2026-12-20)**
- Sync : 4 $/utilisateur/mois (annuel) ou 5 $ (mensuel) ; E2E AES-256 ; historique de versions ; collaboration sur vault partagé - [obsidian.md/pricing](https://obsidian.md/pricing) [VÉRIFIÉ]
- Publish : 8 $/site/mois (annuel) ou 10 $ (mensuel), avec graphe et recherche plein texte sur le site publié - [obsidian.md/pricing](https://obsidian.md/pricing) [VÉRIFIÉ]
- Catalyst : 25 $ une fois (accès anticipé aux bêtas) ; licence Commercial : 50 $/utilisateur/an - [obsidian.md/pricing](https://obsidian.md/pricing) [VÉRIFIÉ]
- App gratuite y compris usage commercial (licence commerciale optionnelle depuis 2025) - [Obsidian blog "free for work"](https://obsidian.md/blog/free-for-work/) [ANTÉRIEUR]
- La page pricing ne mentionne plus de paliers Sync Standard/Plus ni de quotas de stockage : changement possible par rapport à 2024-2025 (Standard 4 $ / Plus 8 $), à confirmer - [obsidian.md/pricing](https://obsidian.md/pricing) [VÉRIFIÉ : absence constatée]
- Self-hosting : pas de serveur Sync officiel auto-hébergeable ; alternatives communautaires (Git, Syncthing, plugins tiers) - [ANTÉRIEUR, pas de source relue]

**Plateformes**
- Windows, macOS, Linux (Electron), iOS, Android (Capacitor) - [obsidian.md/download](https://obsidian.md/download) [ANTÉRIEUR]

### Inferences
- Le marché accepte un cœur fermé si les données restent des fichiers ouverts : c'est l'argument n°1 d'Obsidian.
- Le fait que 11 % des plugins soient "IA" et que Smart Connections soit devenu un standard montre une forte demande pour exactement la proposition de Brain (liens automatiques par embeddings), aujourd'hui servie par des plugins tiers inégaux (bugs Ollama, découpage freemium).
- Bases + kanban natif : Obsidian converge vers le modèle "base de données" de Notion/Anytype tout en gardant le markdown.

### Gaps
- Quotas exacts de stockage Sync et durée d'historique en 2026 non trouvés sur la page pricing.
- Date de lancement initial de Bases (1.9, 2025 selon mémoire) non revérifiée.
- Pas vérifié si Obsidian a annoncé une IA native fin 2026 (aucun indice dans les changelogs lus).

## Obsidian - design system

### Takeaway
Obsidian possède le design system documenté le plus explicite des trois : une référence publique de variables CSS structurée en Foundations / Components / Editor / Plugins / Window / Publish, une grille d'espacement 4 px, une échelle de gris `--color-base-00..100`, un accent HSL unique configurable, et des icônes Lucide.

### Cited Findings
- Structure de la référence : Foundations (Borders, Colors, Cursor, Icons, Layers, Radiuses, Spacing, Typography), Components (Button, Checkbox, Dialog, Modal, Multi-select, Navigation, Popover, Slider, Tabs, Text input, Toggle...), Editor (Block, Callout, Code, Embed, Headings, Link, List, Properties, Table, Tag...), Plugins (Canvas, File explorer, Graph, Search), Window (Divider, Ribbon, Scrollbar, Status bar, Window frame, Workspace), Obsidian Publish - [CSS variables](https://docs.obsidian.md/Reference/CSS+variables/CSS+variables) [VÉRIFIÉ]
- Couleurs : échelle neutre `--color-base-00` (#ffffff clair / #1c1c1c sombre) à `--color-base-100` (#222222 / #dadada), paliers 05,10,20,25,30,35,40,50,60,70 - [Colors](https://docs.obsidian.md/Reference/CSS+variables/Foundations/Colors) [VÉRIFIÉ]
- Accent : `--accent-h: 258`, `--accent-s: 88%`, `--accent-l: 66%` (violet), dérivés `--color-accent`, `--color-accent-1/2`, `--interactive-accent` - [Colors](https://docs.obsidian.md/Reference/CSS+variables/Foundations/Colors) [VÉRIFIÉ]
- Palette étendue (clair/sombre) : red #e93147/#fb464c, orange #ec7500/#e9973f, yellow #e0ac00/#e0de71, green #08b94e/#44cf6e, cyan #00bfbc/#53dfdd, blue #086ddd/#027aff, purple #7852ee/#a882ff, pink #d53984/#fa99cd - [Colors](https://docs.obsidian.md/Reference/CSS+variables/Foundations/Colors) [VÉRIFIÉ]
- Sémantique : `--background-primary`, `--text-normal`, `--text-muted`, `--text-faint` - [Colors](https://docs.obsidian.md/Reference/CSS+variables/Foundations/Colors) [VÉRIFIÉ]
- Espacement : grille 4 px, `--size-4-1` (4px) ... `--size-4-18` (72px) ; grille fine 2 px `--size-2-1..3` à utiliser "sparingly" - [Spacing](https://docs.obsidian.md/Reference/CSS+variables/Foundations/Spacing) [VÉRIFIÉ]
- Typo : `--font-interface-theme`, `--font-text-theme`, `--font-monospace-theme` ; `--font-text-size: 16px` (réglable) ; UI : `--font-ui-smaller 12px`, `--font-ui-small 13px`, `--font-ui-medium 15px`, `--font-ui-large 20px` ; graisses 100-900 ; `--line-height-normal 1.5`, `--line-height-tight 1.3` - [Typography](https://docs.obsidian.md/Reference/CSS+variables/Foundations/Typography) [VÉRIFIÉ]
- Thémage des coins via la propriété CSS `corner-shape` (remplace `-electron-corner-smoothing`, Chromium 139+), variables pour offset des "traffic lights" macOS - [Changelog 1.12.0](https://obsidian.md/changelog/2026-02-10-desktop-v1.12.0/) [VÉRIFIÉ]
- Icônes : Lucide (API `setIcon`, `addRibbonIcon` avec noms Lucide) - [docs.obsidian.md - Icons](https://docs.obsidian.md/Plugins/User+interface/Icons) [ANTÉRIEUR]
- Composants de navigation : ribbon vertical à gauche, sidebars gauche/droite repliables (explorateur, recherche, backlinks, outline, graph local), onglets et splits, palette de commandes (Cmd/Ctrl+P), quick switcher (Cmd/Ctrl+O), status bar (bas droite) - [Window variables](https://docs.obsidian.md/Reference/CSS+variables/CSS+variables) [VÉRIFIÉ pour l'existence des composants] ; raccourcis [ANTÉRIEUR]

### Inferences
- Un seul accent HSL + échelle de gris neutre = thème sobre, très facile à surcharger ; c'est ce qui permet 1 124 thèmes.
- UI dense, orientée power users (ribbon, panneaux multiples, palette de commandes) ; courbe d'apprentissage connue.
- **À prendre pour Brain** : tokens publics et stables (grille 4 px, échelle base-00..100, accent HSL), palette de commandes + quick switcher, local graph dans la sidebar, format ouvert type JSON Canvas pour les boards, CLI/URI pour l'automatisation, Lucide (MIT) comme set d'icônes.
- **À éviter** : IA déléguée à des plugins tiers fragiles (Brain doit l'intégrer nativement) ; surcharge de panneaux au premier lancement ; Electron (Brain/Tauri = avantage poids/mémoire) ; sync propriétaire non auto-hébergeable.

### Gaps
- Valeurs par défaut des font stacks et des tailles de titres non documentées sur la page Typography.
- Pas de fichier Figma officiel public trouvé (non recherché en profondeur).

## Logseq - fonctionnalités et statut (OG vs DB)

### Takeaway
Logseq s'est scindé le 24 avril 2026 en deux produits : **Logseq OG** (graphes markdown, maintenance seule) et **Logseq** (graphes base de données SQLite, version "2.0"). La version DB est toujours en **bêta** fin 2026 (2.0.x), avec sync E2E en test restreint et collaboration temps réel encore à l'état d'objectif. Outliner à blocs, références de blocs, requêtes, journaux quotidiens restent le cœur.

### Cited Findings
**Statut**
- Annonce du 24/04/2026 : "Logseq is splitting into two distinct products". OG = graphes markdown fichiers, mises à jour sécurité/Electron mais pas de nouvelles fonctionnalités ; Logseq = graphes DB, app principale - [Annonce officielle](https://logseq.io/p/e3YDyX5AYr) [VÉRIFIÉ]
- Pas de migration forcée ; deux apps mobiles distinctes (OG et DB) ; les utilisateurs OG desktop doivent utiliser l'app mobile OG - [Annonce](https://logseq.io/p/e3YDyX5AYr) [VÉRIFIÉ] ; [FAQ non officielle](https://logseq.io/page/e87c7359-51f7-44fe-87b3-4a0cd9f2dee3/695feeec-88be-4c5b-8bf2-572513c2f730) [extrait]
- Première bêta publique DB taguée 2.0.1 ; date contradictoire : 13 juillet 2026 selon plusieurs sources vs post forum du 1er mai 2026 citant déjà le tag 2.0.1 - [gitclear 2.0.1](https://www.gitclear.com/open_repos/logseq/logseq/release/2.0.1); [forum changelog](https://discuss.logseq.com/t/logseq-db-changelog/30013/37) [extraits, CONFLIT]
- Bêtas suivantes : 2.0.2 (oct. 2026), 2.0.3, 2.0.4 (~déc. 2026) ; aucune version stable trouvée - [releasebot](https://releasebot.io/updates/logseq) [extrait, source agrégateur]
- La couverture de la bêta signale un risque de perte de données et recommande des sauvegardes ; app mobile et sync RTC encore en alpha - [kompozy](https://kompozy.io/news/logseq-2-0-db-version-beta) [extrait, source secondaire]

**Stockage / format**
- Graphes DB stockés en SQLite ; export en fichiers `.sqlite` binaires ; "Markdown Mirror" opt-in par graphe = copie markdown en lecture seule synchronisée sur disque ; aller-retour markdown bidirectionnel sur une branche, pas encore livré (mai 2026) - [What's new May 16 2026](https://discuss.logseq.com/t/whats-new-with-logseq-db-may-16th-2026/35020) [VÉRIFIÉ]
- L'annonce indique que le support markdown dans la version DB est encore à l'étude (ex. un fichier markdown = un bloc) - [Annonce](https://logseq.io/p/e3YDyX5AYr) [VÉRIFIÉ]

**Organisation / édition**
- Outliner : tout est bloc ; slash commands ; références et embeds de blocs ; pages ; journaux quotidiens ; requêtes simples et avancées (Datalog) - [docs.logseq.com](https://docs.logseq.com/) [ANTÉRIEUR]
- Version DB : tags = classes (avec hiérarchie), propriétés typées ; nouveau type de propriété `:asset` (grille de vignettes images/PDF) ; requêtes multi-parties via CLI (`qmd query`) - [What's new May 16 2026](https://discuss.logseq.com/t/whats-new-with-logseq-db-may-16th-2026/35020) [VÉRIFIÉ]
- Promesses DB : requêtes et linked references plus rapides, graphes de 50k pages, serveur MCP, API plugin avec SDK ClojureScript, publication de pages - [Annonce](https://logseq.io/p/e3YDyX5AYr) [VÉRIFIÉ]
- Graph view reconstruit (printemps 2026) - [Forum changelog 04-27 -> 05-16](https://discuss.logseq.com/t/logseq-db-changelog/30013/37) [extrait]
- Whiteboards (tldraw) : présents dans OG ; aucun statut trouvé pour la version DB - [Gaps]

**Capture**
- Mobile : migration Capacitor 8 ; enregistrement audio ajouté sur mobile - [What's new May 16](https://discuss.logseq.com/t/whats-new-with-logseq-db-may-16th-2026/35020); [Annonce](https://logseq.io/p/e3YDyX5AYr) [VÉRIFIÉ]

**IA / recherche**
- Pas de recherche sémantique native mentionnée ; skill agent `logseq-answer-machine` pour du Q&A sur un graphe ; corrections plein texte - [What's new May 16](https://discuss.logseq.com/t/whats-new-with-logseq-db-may-16th-2026/35020) [VÉRIFIÉ]

**Sync / collaboration / prix**
- Sync E2E, sync auto-hébergeable et "real-time collaboration" annoncés comme objectifs ; invitations Sync et TestFlight envoyées aux sponsors Open Collective (15 $/mois) - [Annonce](https://logseq.io/p/e3YDyX5AYr) [VÉRIFIÉ]
- Prix public de Logseq Sync non trouvé - [What's new May 16](https://discuss.logseq.com/t/whats-new-with-logseq-db-may-16th-2026/35020) [VÉRIFIÉ : absence]

**Plugins / open source**
- Plugins : renderers de blocs personnalisés, flux de désinstallation, recherche marketplace par description, vignettes - [What's new May 16](https://discuss.logseq.com/t/whats-new-with-logseq-db-may-16th-2026/35020) [VÉRIFIÉ]
- Open source AGPL-3.0, ClojureScript, dépôt github.com/logseq/logseq - [GitHub](https://github.com/logseq/logseq) [ANTÉRIEUR pour la licence]

### Inferences
- La migration markdown -> SQLite a pris ~3 ans et a fracturé la communauté (fils "use OG indefinitely") : signal fort que le choix du format de stockage est structurant et difficile à changer tard.
- Logseq valide l'hybride "DB comme source de vérité + projection markdown en lecture seule" : modèle pertinent pour Brain (SQLite + embeddings, export markdown).

### Gaps
- Date exacte de la 1re bêta DB (mai vs juillet 2026) : conflit non résolu.
- Statut des whiteboards en version DB non trouvé.
- Prix de Logseq Sync et disponibilité générale non trouvés.
- Nombre de plugins Logseq non trouvé.

## Logseq - design system

### Takeaway
Logseq n'a pas de design system documenté publiquement équivalent à Obsidian : le thémage passe par `custom.css` et des variables `--ls-*` (ex. `--ls-primary-background-color`), avec des sélecteurs `html[data-theme="dark"]`. La communauté décrit le thémage comme "chaotique".

### Cited Findings
- La variable réellement utilisée est `--ls-primary-background-color` ; surcharger les variables d'un thème tiers ne marche pas sans cibler les noms `--ls-` - [Forum Logseq](https://discuss.logseq.com/t/catppuccin-variable-in-custom-css-doesnt-work/28325) [extrait]
- Thèmes sombres définis via `html[data-theme="dark"]` en assignant les variables `--ls-*` - [Gist communautaire](https://gist.github.com/kuno/d7858ae61cefee3ee55fd7b7981fcb58) [extrait]
- Méthode recommandée : inspecter avec les devtools puis copier les règles dans custom.css - [Forum](https://discuss.logseq.com/t/css-code-that-controls-the-background-color/20649) [extrait]
- Fil "CSS and theming... currently somehow chaotic" - [Forum](https://discuss.logseq.com/t/css-and-theming-currently-somehow-chaotic/8073) [titre vérifié]
- Navigation : sidebar gauche (Journals, Flashcards, Graph, All pages, favoris, récents), sidebar droite (contenus ouverts en shift-clic, TOC), recherche/palette Cmd/Ctrl+K - [docs.logseq.com](https://docs.logseq.com/) [ANTÉRIEUR]
- Iconographie : Tabler Icons - [ANTÉRIEUR, non vérifié]
- Version 0.10+/DB : UI refondue avec composants inspirés shadcn/Radix (couleurs accent Radix sélectionnables) - [ANTÉRIEUR, non vérifié cette session]

### Inferences
- **À prendre pour Brain** : journal quotidien comme point d'entrée par défaut (zéro friction de capture) ; références de blocs ; sidebar droite pour ouvrir du contexte sans quitter la note ; projection markdown en lecture seule depuis la DB.
- **À éviter** : changement de format tardif et fracture produit ; variables CSS non documentées ; tout-outliner imposé (repousse les utilisateurs qui veulent écrire en prose) ; bêta longue avec avertissements de perte de données.

### Gaps
- Pas de documentation officielle des variables de thème trouvée ; pas de fichiers Figma publics trouvés.
- Iconographie et usage de Radix dans la version DB non confirmés.

## Anytype - fonctionnalités, stockage, prix

### Takeaway
Anytype est un "everything app" local-first à objets typés (types, relations, sets/collections, vues), avec chiffrement zéro-connaissance via son protocole any-sync, des espaces partagés et désormais des chats/canaux. Code "source available" (pas OSI). Pas d'IA native fin 2026, mais une Local API + serveur MCP officiel. Grille tarifaire changée le 4 nov. 2026 (Plus/Pro/Ultra) selon un agrégateur, non confirmé sur le site.

### Cited Findings
**Versions / nouveautés**
- Desktop 0.54.0 "Focus & Flow" (fév. 2026) : onglets (multi-objets, épingler, détacher en fenêtre, inter-espaces), filtres avancés AND/OR, valeurs dynamiques ("Current User", "This Object"), titres repliables, recherche dans les chats - [Blog fév. 2026](https://blog.anytype.io/february-community-update-2026/) [VÉRIFIÉ]
- Roadmap avr. 2026 : rappels sur blocs, "object threads" (commentaires collaboratifs), appliquer un template à un objet existant, favoris personnels dans espaces partagés ; cadence ~6 releases/an - [Blog fév. 2026](https://blog.anytype.io/february-community-update-2026/) [VÉRIFIÉ]
- "Collections 2.0" exploratoire : un objet pourrait ne plus avoir un seul type ; objets définis par leurs relations - [Blog fév. 2026](https://blog.anytype.io/february-community-update-2026/) [VÉRIFIÉ]
- v0.57.4 (3 oct. 2026) dernière stable desktop citée ; 0.57.0 ajoute recherche globale inter-espaces et recherche de messages inter-chats - [blockchainreporter, nov. 2026](https://blockchainreporter.net/anytype-a-comprehensive-review-of-the-everything-app/); [releasebot](https://releasebot.io/updates/anyproto/anytype-ts) [extraits, sources secondaires]

**Modèle**
- Objets typés + relations ; Sets (requêtes par type/relation) et Collections ; vues grille/liste/galerie/kanban/calendrier ; éditeur à blocs avec slash commands ; graphe ; widgets dans la sidebar - [doc.anytype.io](https://doc.anytype.io/) [ANTÉRIEUR]

**IA**
- Pas d'IA native ni recherche sémantique en 2026 - [toolradar](https://toolradar.com/tools/anytype.md) [extrait, secondaire]
- Principe affiché : choix utilisateur entre pas d'IA, IA locale, IA cloud ou hybride ; prototype expérimental d'agent local avec clé API utilisant les objets Anytype comme mémoire - [Blog fév. 2026](https://blog.anytype.io/february-community-update-2026/) [VÉRIFIÉ]
- Local API (developer preview), livrée avec l'app desktop, uniquement sur localhost, spec OpenAPI sur developers.anytype.io - [doc Local API](https://doc.anytype.io/anytype/features/local-api.md) [extrait]
- Serveur MCP officiel MIT `anyproto/anytype-mcp` (npm, clé API + header `Anytype-Version`), API locale sur 127.0.0.1:31009 - [README anytype-mcp](https://raw.githubusercontent.com/anyproto/anytype-mcp/main/README.md); [fork ohneben](https://glama.ai/mcp/servers/ohneben/Anytype-MCP) [extraits]

**Sync / stockage / self-hosting**
- "Zero-knowledge encryption powered by any-sync" - [anytype-ts README](https://github.com/anyproto/anytype-ts) [VÉRIFIÉ]
- Dépassement des limites : les espaces cessent de synchroniser via le backup node et restent en sync/stockage local uniquement - [Doc monetization](https://doc.anytype.io/anytype-docs/advanced/monetization) [VÉRIFIÉ]
- Self-hosting du réseau de sync possible (any-sync-bundle, MongoDB 7 + RedisStack, ports 33010/tcp, 33020/udp) ; les self-hosters gèrent eux-mêmes les limites viewers/editors - [Codeberg Safecast guide](https://codeberg.org/Safecast/AnyType-VPS) [extrait] ; [Doc monetization](https://doc.anytype.io/anytype-docs/advanced/monetization) [VÉRIFIÉ]
- CRDT + stockage local, sync P2P en réseau local possible - [any-sync GitHub](https://github.com/anyproto/any-sync) [ANTÉRIEUR]

**Collaboration**
- Espaces partagés, chats/canaux/DM, transfert de propriété de canal ; object threads prévus - [Blog fév. 2026](https://blog.anytype.io/february-community-update-2026/) [VÉRIFIÉ]
- Une revue estime que les espaces partagés manquent de co-édition temps réel et de gestion d'équipe - [résultats agrégés](https://checkthat.ai/brands/anytype/pricing) [extrait, secondaire, à prendre avec prudence]

**Prix**
- Free : 1 GB d'espace réseau, 3 espaces partagés, 3 membres par espace (consensus des agrégateurs) - [toolradar](https://toolradar.com/tools/anytype/pricing.md) [extrait, secondaire]
- Changement du 4 nov. 2026 : Plus 4 $/mois, Pro 8 $/mois, Ultra 16 $/mois ; Builder et Co-Creator supprimés (source unique, agrégateur) - [toolradar](https://toolradar.com/tools/anytype?alert=anytype) [extrait, NON CONFIRMÉ]
- Anciens prix Builder/Co-Creator contradictoires selon les sources (99 $/an et 299 $/an le plus souvent cité) - [aisotools](https://aisotools.com/pricing/anytype) [extrait, CONFLIT]
- 50 % de réduction contributeurs et étudiants ; tier B2B/éducation prévu (jusqu'à 20 éditeurs supplémentaires par espace) ; plans payants = plus de stockage, canaux partagés illimités, ANY ID personnalisé - [Doc monetization](https://doc.anytype.io/anytype-docs/advanced/monetization) [VÉRIFIÉ]
- La page anytype.io/pricing n'a pas pu être lue (rendu JS) - [anytype.io/pricing](https://anytype.io/pricing) [échec fetch]

**Open source / stack**
- Licence "Any Source Available License 1.0" (pas OSI) ; client desktop Electron + TypeScript ; moteur `anytype-heart` en Go (protobuf) ; 9,2k étoiles - [anytype-ts](https://github.com/anyproto/anytype-ts) [VÉRIFIÉ]
- Plateformes : Windows, macOS, Linux, iOS, Android - [anytype.io/download](https://anytype.io/download) [ANTÉRIEUR]

### Inferences
- Anytype est le concurrent le plus proche de Brain sur l'architecture (local-first, E2E, sync auto-hébergeable, cœur natif non-JS en Go) et sur la cible "company brain" (espaces partagés, chats).
- Leur absence d'IA native et leur positionnement "IA au choix, locale possible" laissent une fenêtre pour Brain sur le lien automatique par embeddings.

### Gaps
- Prix officiels actuels non confirmés (page pricing illisible) ; changement du 4/11/2026 issu d'une seule source.
- Import/export précis (Notion, markdown, Any-Block, protobuf) non revérifié cette session.
- Web clipper : existence officielle non vérifiée.

## Anytype - design system

### Takeaway
Anytype a une identité visuelle soignée (UI épurée, beaucoup de blanc, widgets en sidebar, iconographie propre, emojis/images comme icônes d'objets) mais aucun design system public documenté (pas de référence de variables CSS ni de fichiers Figma trouvés). Thémage utilisateur limité (clair/sombre/système).

### Cited Findings
- Le README du client ne mentionne ni Figma ni fichiers de design - [anytype-ts](https://github.com/anyproto/anytype-ts) [VÉRIFIÉ]
- Patterns de navigation 2026 : onglets (épinglables, détachables, inter-espaces) - [Blog fév. 2026](https://blog.anytype.io/february-community-update-2026/) [VÉRIFIÉ]
- Sidebar à widgets (favoris, récents, sets, collections), sélecteur d'espaces vertical, recherche globale Cmd/Ctrl+K, éditeur à blocs avec poignées et slash menu, icône/couverture par objet - [doc.anytype.io](https://doc.anytype.io/) [ANTÉRIEUR]
- Pas de custom CSS officiel ; thèmes clair/sombre - [ANTÉRIEUR, non vérifié]

### Inferences
- **À prendre pour Brain** : objets typés + vues (grille/kanban/galerie/calendrier) sur une même donnée ; filtres dynamiques ("This Object") ; onglets détachables ; Local API + MCP pour ouvrir les données aux agents ; sync auto-hébergeable et E2E ; "IA au choix" (aucune/locale/cloud).
- **À éviter** : modèle conceptuel lourd (types/relations/sets/collections) qui déroute les nouveaux utilisateurs, au point qu'Anytype explore lui-même "Collections 2.0" ; licence non OSI (frein communauté) ; grille tarifaire instable ; pas de markdown sur disque (lock-in perçu).

### Gaps
- Pas de typographie, palette ou tokens publics trouvés.
- Bibliothèque d'icônes utilisée non identifiée.
